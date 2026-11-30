pub use super::_entities::xendit_callbacks::{ActiveModel, Column, Entity, Model};
use chrono::{DateTime, Utc};
use loco_rs::prelude::*;
use sea_orm::QuerySelect;
use serde_json::Value;

use super::{payment_pages, payment_pages::PaymentReport, refunds};
use crate::payments::report::Report;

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

impl Model {
    /// Keeps a verified callback until it is applied.
    ///
    /// # Errors
    ///
    /// When the insert fails.
    pub async fn store(db: &DatabaseConnection, payload: Value) -> ModelResult<Self> {
        Ok(ActiveModel {
            payload: ActiveValue::set(payload),
            ..Default::default()
        }
        .insert(db)
        .await?)
    }

    /// Applies a stored callback once. Safe to run again, also at the same
    /// time: what it changes is idempotent.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn process(
        db: &DatabaseConnection,
        subject_prefix: &str,
        id: Uuid,
    ) -> ModelResult<()> {
        let Some(callback) = Entity::find_by_id(id).one(db).await? else {
            return Ok(());
        };
        if callback.processed_at.is_some() {
            return Ok(());
        }
        let known = match Report::parse(&callback.payload) {
            Some(Report::Payment {
                id,
                gateway_payment_id,
                status,
                method,
                channel,
                paid_at,
            }) => {
                let report = PaymentReport {
                    gateway_payment_id,
                    status,
                    method,
                    channel,
                    paid_at,
                };
                payment_pages::Model::apply(db, subject_prefix, id, report).await?
            }
            Some(Report::Refund {
                id,
                gateway_refund_id,
                outcome,
            }) => {
                refunds::Model::apply(db, subject_prefix, id, gateway_refund_id, outcome).await?
            }
            None => true,
        };
        if !known {
            tracing::warn!(callback = %callback.id, "Xendit reported on something we do not know");
        }
        let mut update = callback.into_active_model();
        update.processed_at = ActiveValue::set(Some(Utc::now().into()));
        update.update(db).await?;
        Ok(())
    }

    /// Callbacks received before `before` and still not applied, oldest first.
    ///
    /// # Errors
    ///
    /// When the query fails.
    pub async fn unprocessed(
        db: &DatabaseConnection,
        before: DateTime<Utc>,
        limit: u64,
    ) -> ModelResult<Vec<Self>> {
        Ok(Entity::find()
            .filter(Column::ProcessedAt.is_null())
            .filter(Column::CreatedAt.lt(before))
            .order_by_asc(Column::Id)
            .limit(limit)
            .all(db)
            .await?)
    }
}
