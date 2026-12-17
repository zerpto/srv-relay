//! The message log: each message other services queue and how sending it went.
//!
//! [`Model::receive`] records a job (once per id), [`Model::claim`] starts an
//! attempt and [`Model::finish`] records its outcome, plans the next attempt
//! and publishes `message.updated`. Only metadata is kept: `payload` (the
//! job's `data`) is needed to try again and is cleared once the message is
//! `sent` or `failed`. Never log it or return it.

pub use super::_entities::messages::{ActiveModel, Column, Entity, Model};
use chrono::{DateTime, Duration, Utc};
use loco_rs::{
    model::query::{self, PageResponse, PaginationQuery},
    prelude::*,
};
use sea_orm::QuerySelect;
use serde_json::{json, Value};
use zerpto_core::relay::RelayMessage;

use super::{
    message_attempts,
    message_filter::MessageFilter,
    message_status::{FAILED, QUEUED, RETRYING, SENDING, SENT},
};
use crate::{events::publish::publish, mailers::delivery_error::DeliveryError};

/// Attempts before a message is given up.
pub const MAX_ATTEMPTS: i32 = 5;

/// The wait after failed attempt 1, 2, 3 and 4.
const BACKOFF_MINUTES: [i64; 4] = [1, 5, 30, 120];

/// How long one attempt owns a message. Longer than the SMTP timeout, so two
/// attempts never run at once.
const fn lease() -> Duration {
    Duration::minutes(2)
}

/// The wait before the attempt after `attempts` failed ones.
fn backoff(attempts: i32) -> Duration {
    let index = usize::try_from(attempts.max(1) - 1).unwrap_or(0);
    Duration::minutes(BACKOFF_MINUTES[index.min(BACKOFF_MINUTES.len() - 1)])
}

/// The tenant as a plain UUID. Senders should send it plain; an API id
/// (`ten-<uuid>`) is accepted too.
fn plain_tenant_id(tenant_id: &str) -> Option<Uuid> {
    let tenant_id = tenant_id.trim();
    let id = Uuid::parse_str(tenant_id.strip_prefix("ten-").unwrap_or(tenant_id)).ok();
    if id.is_none() {
        tracing::warn!("a relay message names a tenant that is not a UUID; it is kept without one");
    }
    id
}

/// An attempt this run owns: send, then pass it to [`Model::finish`].
#[derive(Debug)]
pub struct Claimed {
    pub message: Model,
    pub attempt: message_attempts::Model,
}

#[async_trait::async_trait]
impl ActiveModelBehavior for ActiveModel {
    async fn before_save<C>(mut self, _db: &C, insert: bool) -> std::result::Result<Self, DbErr>
    where
        C: ConnectionTrait,
    {
        if insert && self.id.is_not_set() {
            self.id = ActiveValue::Set(Uuid::now_v7());
        }
        if !insert && self.updated_at.is_unchanged() {
            self.updated_at = ActiveValue::Set(Utc::now().into());
        }
        Ok(self)
    }
}

impl Model {
    /// Records a queued job as `queued`. The id is the sender's when it gave
    /// one, so a job queued twice is one message and is sent once: the
    /// second call returns the stored row unchanged.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn receive(db: &DatabaseConnection, job: &RelayMessage) -> ModelResult<Self> {
        let id = job.id.unwrap_or_else(Uuid::now_v7);
        let row = ActiveModel {
            id: ActiveValue::set(id),
            tenant_id: ActiveValue::set(job.tenant_id.as_deref().and_then(plain_tenant_id)),
            source_service: ActiveValue::set(job.source_service.clone()),
            channel: ActiveValue::set(job.channel.clone()),
            template: ActiveValue::set(job.template.clone()),
            recipient: ActiveValue::set(job.recipient.clone()),
            status: ActiveValue::set(QUEUED.to_string()),
            attempts: ActiveValue::set(0),
            payload: ActiveValue::set(Some(job.data.clone())),
            ..Default::default()
        };
        Entity::insert(row)
            .on_conflict_do_nothing()
            .exec_without_returning(db)
            .await?;
        Entity::find_by_id(id)
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Whether an attempt may start now.
    fn claimable(&self, now: DateTime<Utc>) -> bool {
        match self.status.as_str() {
            QUEUED => true,
            RETRYING => self.next_attempt_at.is_none_or(|at| at <= now),
            // The run that started it stopped before it recorded the outcome.
            SENDING => self.locked_until.is_none_or(|until| until <= now),
            _ => false,
        }
    }

    /// Starts the next attempt, unless the message is final, not due yet, or
    /// another run is sending it (then `None`).
    ///
    /// An attempt left `sending` by a run that stopped is closed as failed:
    /// whether that mail left is not known, so it may arrive twice.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn claim(db: &DatabaseConnection, id: Uuid) -> ModelResult<Option<Claimed>> {
        let txn = db.begin().await?;
        let Some(row) = Entity::find_by_id(id).lock_exclusive().one(&txn).await? else {
            return Ok(None);
        };
        let now = Utc::now();
        if !row.claimable(now) {
            return Ok(None);
        }
        if row.status == SENDING {
            let open = message_attempts::Entity::find()
                .filter(message_attempts::Column::MessageId.eq(id))
                .filter(message_attempts::Column::Status.eq(SENDING))
                .all(&txn)
                .await?;
            for attempt in open {
                let mut update = attempt.into_active_model();
                update.status = ActiveValue::set(FAILED.to_string());
                update.error_message =
                    ActiveValue::set(Some("stopped before the outcome was known".to_string()));
                update.finished_at = ActiveValue::set(Some(now.into()));
                update.update(&txn).await?;
            }
        }

        let number = row.attempts + 1;
        let mut update = row.into_active_model();
        update.status = ActiveValue::set(SENDING.to_string());
        update.attempts = ActiveValue::set(number);
        update.next_attempt_at = ActiveValue::set(None);
        update.locked_until = ActiveValue::set(Some((now + lease()).into()));
        let message = update.update(&txn).await?;

        let attempt = message_attempts::ActiveModel {
            message_id: ActiveValue::set(id),
            number: ActiveValue::set(number),
            status: ActiveValue::set(SENDING.to_string()),
            started_at: ActiveValue::set(now.into()),
            ..Default::default()
        }
        .insert(&txn)
        .await?;
        txn.commit().await?;
        Ok(Some(Claimed { message, attempt }))
    }

    /// Records how an attempt ended: `sent`, `retrying` with the time of the
    /// next attempt, or `failed` when the error is permanent or this was the
    /// last attempt. A final message loses its `payload`. Publishes
    /// `message.updated` in the same transaction when the message has a
    /// tenant (events need one).
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn finish(
        db: &DatabaseConnection,
        subject_prefix: &str,
        claimed: Claimed,
        outcome: Result<(), DeliveryError>,
    ) -> ModelResult<Self> {
        let now = Utc::now();
        let Claimed { message, attempt } = claimed;
        let attempts = message.attempts;

        let mut attempt = attempt.into_active_model();
        attempt.finished_at = ActiveValue::set(Some(now.into()));
        let mut update = message.into_active_model();
        update.locked_until = ActiveValue::set(None);
        let error_code = match &outcome {
            Ok(()) => {
                attempt.status = ActiveValue::set(SENT.to_string());
                update.status = ActiveValue::set(SENT.to_string());
                update.sent_at = ActiveValue::set(Some(now.into()));
                update.payload = ActiveValue::set(None);
                None
            }
            Err(err) => {
                attempt.status = ActiveValue::set(FAILED.to_string());
                attempt.error_code = ActiveValue::set(Some(err.code.to_string()));
                attempt.error_message = ActiveValue::set(Some(err.message.clone()));
                update.last_error_code = ActiveValue::set(Some(err.code.to_string()));
                if err.retryable() && attempts < MAX_ATTEMPTS {
                    update.status = ActiveValue::set(RETRYING.to_string());
                    update.next_attempt_at =
                        ActiveValue::set(Some((now + backoff(attempts)).into()));
                } else {
                    update.status = ActiveValue::set(FAILED.to_string());
                    update.payload = ActiveValue::set(None);
                }
                Some(err.code)
            }
        };

        let txn = db.begin().await?;
        attempt.update(&txn).await?;
        let message = update.update(&txn).await?;
        if let Some(tenant_id) = message.tenant_id {
            publish(
                &txn,
                subject_prefix,
                "message.updated",
                tenant_id,
                message.event(error_code),
            )
            .await?;
        }
        txn.commit().await?;
        Ok(message)
    }

    /// The `data` of `zerpto.relay.message.updated`
    /// (`contract.event/events/relay/message.updated.schema.json`).
    fn event(&self, error_code: Option<&str>) -> Value {
        json!({
            "message_id": self.id,
            "source_service": self.source_service,
            "channel": self.channel,
            "template": self.template,
            "status": self.status,
            "attempts": self.attempts,
            "error_code": error_code,
            "next_attempt_at": self.next_attempt_at.map(|at| at.with_timezone(&Utc)),
            "updated_at": self.updated_at.with_timezone(&Utc),
        })
    }

    /// Messages an attempt is due for: retries whose time has come, attempts
    /// whose run stopped, and jobs received but never started. Oldest first.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn due(
        db: &DatabaseConnection,
        now: DateTime<Utc>,
        limit: u64,
    ) -> ModelResult<Vec<Uuid>> {
        // A job's own worker starts it at once; give it time before taking over.
        let stalled = now - Duration::minutes(5);
        Ok(Entity::find()
            .select_only()
            .column(Column::Id)
            .filter(
                Condition::any()
                    .add(
                        Condition::all()
                            .add(Column::Status.eq(RETRYING))
                            .add(Column::NextAttemptAt.lte(now)),
                    )
                    .add(
                        Condition::all()
                            .add(Column::Status.eq(SENDING))
                            .add(Column::LockedUntil.lte(now)),
                    )
                    .add(
                        Condition::all()
                            .add(Column::Status.eq(QUEUED))
                            .add(Column::CreatedAt.lt(stalled)),
                    ),
            )
            .order_by_asc(Column::Id)
            .limit(limit)
            .into_tuple::<Uuid>()
            .all(db)
            .await?)
    }

    /// A tenant's messages, newest first.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn list_for_tenant(
        db: &DatabaseConnection,
        tenant_id: Uuid,
        filter: &MessageFilter,
        pagination: &PaginationQuery,
    ) -> ModelResult<PageResponse<Self>> {
        let mut condition = Condition::all().add(Column::TenantId.eq(tenant_id));
        if let Some(status) = &filter.status {
            condition = condition.add(Column::Status.eq(status.as_str()));
        }
        if let Some(channel) = &filter.channel {
            condition = condition.add(Column::Channel.eq(channel.as_str()));
        }
        if let Some(template) = &filter.template {
            condition = condition.add(Column::Template.eq(template.as_str()));
        }
        if let Some(after) = filter.created_after {
            condition = condition.add(Column::CreatedAt.gt(after));
        }
        if let Some(before) = filter.created_before {
            condition = condition.add(Column::CreatedAt.lt(before));
        }
        query::paginate(
            db,
            Entity::find().order_by_desc(Column::Id),
            Some(condition),
            pagination,
        )
        .await
        .map_err(ModelError::wrap)
    }

    /// One of a tenant's messages with its attempts, first first.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn find_for_tenant(
        db: &DatabaseConnection,
        tenant_id: Uuid,
        id: Uuid,
    ) -> ModelResult<Option<(Self, Vec<message_attempts::Model>)>> {
        let Some(message) = Entity::find_by_id(id)
            .filter(Column::TenantId.eq(tenant_id))
            .one(db)
            .await?
        else {
            return Ok(None);
        };
        let attempts = message_attempts::Model::for_message(db, id).await?;
        Ok(Some((message, attempts)))
    }

    /// Deletes messages (and their attempts) created before `before`.
    ///
    /// # Errors
    ///
    /// When the delete fails.
    pub async fn delete_created_before(
        db: &DatabaseConnection,
        before: DateTime<Utc>,
    ) -> ModelResult<u64> {
        Ok(Entity::delete_many()
            .filter(Column::CreatedAt.lt(before))
            .exec(db)
            .await?
            .rows_affected)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn retries_wait_longer_each_time() {
        assert_eq!(backoff(1), Duration::minutes(1));
        assert_eq!(backoff(2), Duration::minutes(5));
        assert_eq!(backoff(3), Duration::minutes(30));
        assert_eq!(backoff(4), Duration::minutes(120));
    }

    #[test]
    fn a_tenant_api_id_is_read_as_its_uuid() {
        let id = Uuid::now_v7();
        assert_eq!(plain_tenant_id(&id.to_string()), Some(id));
        assert_eq!(plain_tenant_id(&format!("ten-{id}")), Some(id));
        assert_eq!(plain_tenant_id("acme"), None);
    }
}
