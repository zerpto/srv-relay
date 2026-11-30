pub use super::_entities::refunds::{ActiveModel, Column, Entity, Model};
use chrono::Utc;
use loco_rs::prelude::*;
use sea_orm::{prelude::Decimal, QuerySelect, SqlErr};
use serde_json::json;
use zerpto_core::helpers::format_amount;

use super::{
    attempt::{lease, Claim, ACCEPTED, REFUSED, REQUESTED},
    refund_status::{RefundOutcome, PENDING},
};
use crate::events::publish::publish;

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
            self.updated_at = ActiveValue::Set(chrono::Utc::now().into());
        }
        Ok(self)
    }
}

/// A request for a refund, as the caller sent it.
#[derive(Debug, Clone)]
pub struct RefundRequest {
    pub tenant_id: Uuid,
    pub requesting_service: String,
    pub reference: Uuid,
    pub gateway_payment_id: String,
    pub amount: Decimal,
    pub currency: String,
    /// Xendit's name of the reason.
    pub reason: String,
}

impl Model {
    /// The row of the request's key, stored now if it is new. `None` when the
    /// key was used with different data.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn begin(
        db: &DatabaseConnection,
        request: &RefundRequest,
    ) -> ModelResult<Option<Self>> {
        let found = Self::find_by_key(db, &request.requesting_service, request.reference).await?;
        let row = match found {
            Some(row) => row,
            None => {
                let inserted = ActiveModel {
                    tenant_id: ActiveValue::set(request.tenant_id),
                    requesting_service: ActiveValue::set(request.requesting_service.clone()),
                    reference: ActiveValue::set(request.reference),
                    gateway_payment_id: ActiveValue::set(request.gateway_payment_id.clone()),
                    amount: ActiveValue::set(request.amount),
                    currency: ActiveValue::set(request.currency.clone()),
                    reason: ActiveValue::set(request.reason.clone()),
                    state: ActiveValue::set(REQUESTED.to_string()),
                    status: ActiveValue::set(PENDING.to_string()),
                    ..Default::default()
                }
                .insert(db)
                .await;
                match inserted {
                    Ok(row) => row,
                    // The same key arrived at the same time.
                    Err(err)
                        if matches!(err.sql_err(), Some(SqlErr::UniqueConstraintViolation(_))) =>
                    {
                        Self::find_by_key(db, &request.requesting_service, request.reference)
                            .await?
                            .ok_or(ModelError::EntityNotFound)?
                    }
                    Err(err) => return Err(err.into()),
                }
            }
        };
        Ok(row.matches(request).then_some(row))
    }

    fn matches(&self, request: &RefundRequest) -> bool {
        self.tenant_id == request.tenant_id
            && self.gateway_payment_id == request.gateway_payment_id
            && self.amount == request.amount
            && self.currency == request.currency
            && self.reason == request.reason
    }

    /// Takes the attempt over for one call to Xendit.
    ///
    /// # Errors
    ///
    /// When a query fails or the row is gone.
    pub async fn claim(db: &DatabaseConnection, id: Uuid) -> ModelResult<Claim<Self>> {
        let txn = db.begin().await?;
        let row = Self::lock(&txn, id).await?;
        if row.state != REQUESTED {
            return Ok(Claim::Settled(row));
        }
        let now = Utc::now();
        if row.locked_until.is_some_and(|until| until > now) {
            return Ok(Claim::Busy);
        }
        let first = row.attempted_at.is_none();
        let mut update = row.into_active_model();
        if first {
            update.attempted_at = ActiveValue::set(Some(now.into()));
        }
        update.locked_until = ActiveValue::set(Some((now + lease()).into()));
        let row = update.update(&txn).await?;
        txn.commit().await?;
        Ok(Claim::Mine { row, first })
    }

    async fn lock<C: ConnectionTrait>(db: &C, id: Uuid) -> ModelResult<Self> {
        Entity::find_by_id(id)
            .lock_exclusive()
            .one(db)
            .await?
            .ok_or(ModelError::EntityNotFound)
    }

    /// Records that Xendit refused. Repeats of the request are refused too.
    ///
    /// # Errors
    ///
    /// When the update fails.
    pub async fn refuse(self, db: &DatabaseConnection) -> ModelResult<()> {
        let mut update = self.into_active_model();
        update.state = ActiveValue::set(REFUSED.to_string());
        update.locked_until = ActiveValue::set(None);
        update.update(db).await?;
        Ok(())
    }

    /// Forgets a request Xendit cannot take, so its key stays free.
    ///
    /// # Errors
    ///
    /// When the delete fails.
    pub async fn discard(self, db: &DatabaseConnection) -> ModelResult<()> {
        Entity::delete_by_id(self.id).exec(db).await?;
        Ok(())
    }

    /// # Errors
    ///
    /// When the query fails.
    pub async fn find_by_key<C: ConnectionTrait>(
        db: &C,
        requesting_service: &str,
        reference: Uuid,
    ) -> ModelResult<Option<Self>> {
        Ok(Entity::find()
            .filter(Column::RequestingService.eq(requesting_service))
            .filter(Column::Reference.eq(reference))
            .one(db)
            .await?)
    }

    /// Records the refund Xendit took. One that is already done ends here and
    /// is published, because its callback then changes nothing.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn accept(
        db: &DatabaseConnection,
        subject_prefix: &str,
        id: Uuid,
        gateway_refund_id: Option<String>,
        succeeded: bool,
    ) -> ModelResult<Self> {
        let txn = db.begin().await?;
        let row = Self::lock(&txn, id).await?;
        let pending = row.status == PENDING;
        let known = row.gateway_refund_id.clone();
        let mut update = row.into_active_model();
        update.state = ActiveValue::set(ACCEPTED.to_string());
        update.locked_until = ActiveValue::set(None);
        update.gateway_refund_id = ActiveValue::set(gateway_refund_id.or(known));
        let accepted = if succeeded {
            RefundOutcome::Succeeded.as_str()
        } else {
            PENDING
        };
        update.accepted_status = ActiveValue::set(Some(accepted.to_string()));
        let mut row = update.update(&txn).await?;
        if succeeded && pending {
            row = row
                .finish(&txn, subject_prefix, RefundOutcome::Succeeded)
                .await?;
        }
        txn.commit().await?;
        Ok(row)
    }

    /// Applies how Xendit says a refund ended. Safe to repeat: a refund that
    /// already ended is left alone.
    ///
    /// Returns `false` when `id` matches no refund.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn apply(
        db: &DatabaseConnection,
        subject_prefix: &str,
        id: Uuid,
        gateway_refund_id: Option<String>,
        outcome: RefundOutcome,
    ) -> ModelResult<bool> {
        let txn = db.begin().await?;
        let Some(mut row) = Entity::find_by_id(id).lock_exclusive().one(&txn).await? else {
            return Ok(false);
        };
        if row.status != PENDING {
            return Ok(true);
        }
        // The caller was told nothing was refunded.
        if row.state == REFUSED {
            tracing::warn!(refund = %id, "Xendit reported on a refund it had refused");
            return Ok(true);
        }
        if row.gateway_refund_id.is_none() && gateway_refund_id.is_some() {
            let mut update = row.into_active_model();
            update.gateway_refund_id = ActiveValue::set(gateway_refund_id);
            row = update.update(&txn).await?;
        }
        row.finish(&txn, subject_prefix, outcome).await?;
        txn.commit().await?;
        Ok(true)
    }

    /// Ends the refund and queues the event, in the caller's transaction.
    async fn finish<C: ConnectionTrait>(
        self,
        db: &C,
        subject_prefix: &str,
        outcome: RefundOutcome,
    ) -> ModelResult<Self> {
        let mut update = self.into_active_model();
        update.status = ActiveValue::set(outcome.as_str().to_string());
        update.completed_at = ActiveValue::set(Some(Utc::now().into()));
        let row = update.update(db).await?;
        publish(
            db,
            subject_prefix,
            "refund.updated",
            row.tenant_id,
            json!({
                "requesting_service": row.requesting_service,
                "reference": row.reference,
                "gateway_payment_id": row.gateway_payment_id,
                "gateway_refund_id": row.gateway_refund_id,
                "status": row.status,
                "amount": format_amount(&row.amount),
                "currency": row.currency,
                "completed_at": row.completed_at,
            }),
        )
        .await?;
        Ok(row)
    }
}
