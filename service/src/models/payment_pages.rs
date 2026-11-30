pub use super::_entities::payment_pages::{ActiveModel, Column, Entity, Model};
use chrono::{DateTime, Utc};
use loco_rs::prelude::*;
use sea_orm::{prelude::Decimal, QuerySelect, SqlErr};
use serde_json::json;
use zerpto_core::helpers::format_amount;

use super::{
    attempt::{lease, Claim, ACCEPTED, REFUSED, REQUESTED},
    payment_status::PaymentStatus,
};
use crate::{events::publish::publish, payments::xendit::Invoice};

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

/// A request for a payment page, as the caller sent it.
#[derive(Debug, Clone)]
pub struct PageRequest {
    pub tenant_id: Uuid,
    pub requesting_service: String,
    pub reference: Uuid,
    pub amount: Decimal,
    pub currency: String,
    pub description: String,
    pub payer_email: Option<String>,
    pub success_url: String,
    pub cancel_url: String,
    pub lifetime_seconds: i64,
}

/// What Xendit reported about a page.
#[derive(Debug)]
pub struct PaymentReport {
    pub gateway_payment_id: Option<String>,
    pub status: PaymentStatus,
    pub method: Option<String>,
    pub channel: Option<String>,
    pub paid_at: Option<DateTime<Utc>>,
}

impl Model {
    /// The row of the request's key, stored now if it is new. `None` when the
    /// key was used with different data.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn begin(db: &DatabaseConnection, request: &PageRequest) -> ModelResult<Option<Self>> {
        let found = Self::find_by_key(db, &request.requesting_service, request.reference).await?;
        let row = match found {
            Some(row) => row,
            None => {
                let inserted = ActiveModel {
                    tenant_id: ActiveValue::set(request.tenant_id),
                    requesting_service: ActiveValue::set(request.requesting_service.clone()),
                    reference: ActiveValue::set(request.reference),
                    amount: ActiveValue::set(request.amount),
                    currency: ActiveValue::set(request.currency.clone()),
                    description: ActiveValue::set(request.description.clone()),
                    payer_email: ActiveValue::set(request.payer_email.clone()),
                    success_url: ActiveValue::set(request.success_url.clone()),
                    cancel_url: ActiveValue::set(request.cancel_url.clone()),
                    lifetime_seconds: ActiveValue::set(request.lifetime_seconds),
                    state: ActiveValue::set(REQUESTED.to_string()),
                    status: ActiveValue::set(PaymentStatus::Pending.as_str().to_string()),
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

    fn matches(&self, request: &PageRequest) -> bool {
        self.tenant_id == request.tenant_id
            && self.amount == request.amount
            && self.currency == request.currency
            && self.description == request.description
            && self.payer_email == request.payer_email
            && self.success_url == request.success_url
            && self.cancel_url == request.cancel_url
            && self.lifetime_seconds == request.lifetime_seconds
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

    /// Records the page Xendit opened. Leaves the payment status alone: a
    /// callback may already have set it.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn accept(
        db: &DatabaseConnection,
        id: Uuid,
        invoice: &Invoice,
    ) -> ModelResult<Self> {
        let txn = db.begin().await?;
        let mut update = Self::lock(&txn, id).await?.into_active_model();
        update.state = ActiveValue::set(ACCEPTED.to_string());
        update.locked_until = ActiveValue::set(None);
        update.gateway_payment_id = ActiveValue::set(Some(invoice.id.clone()));
        update.payment_url = ActiveValue::set(Some(invoice.invoice_url.clone()));
        update.expires_at = ActiveValue::set(Some(invoice.expiry_date.into()));
        let row = update.update(&txn).await?;
        txn.commit().await?;
        Ok(row)
    }

    /// Applies what Xendit reported and queues the event for the requesting
    /// service. Safe to repeat and to receive late or out of order: a paid
    /// page never changes again, an expired one becomes paid when the money
    /// arrives, and a report that changes nothing publishes nothing.
    ///
    /// Returns `false` when `id` matches no page.
    ///
    /// # Errors
    ///
    /// When a query fails.
    pub async fn apply(
        db: &DatabaseConnection,
        subject_prefix: &str,
        id: Uuid,
        report: PaymentReport,
    ) -> ModelResult<bool> {
        let txn = db.begin().await?;
        let Some(page) = Entity::find_by_id(id).lock_exclusive().one(&txn).await? else {
            return Ok(false);
        };
        if let (Some(known), Some(reported)) =
            (&page.gateway_payment_id, &report.gateway_payment_id)
        {
            if known != reported {
                tracing::warn!(page = %id, "Xendit reported another invoice for this page");
                return Ok(true);
            }
        }
        if page.status == PaymentStatus::Paid.as_str() || page.status == report.status.as_str() {
            return Ok(true);
        }

        let paid = report.status == PaymentStatus::Paid;
        let state = page.state.clone();
        let gateway_payment_id = page.gateway_payment_id.clone();
        let mut update = page.into_active_model();
        update.status = ActiveValue::set(report.status.as_str().to_string());
        if gateway_payment_id.is_none() {
            update.gateway_payment_id = ActiveValue::set(report.gateway_payment_id);
        }
        if report.method.is_some() {
            update.method = ActiveValue::set(report.method);
        }
        if report.channel.is_some() {
            update.channel = ActiveValue::set(report.channel);
        }
        if paid {
            let paid_at = report.paid_at.unwrap_or_else(Utc::now);
            update.paid_at = ActiveValue::set(Some(paid_at.into()));
        }
        let page = update.update(&txn).await?;
        if state == REFUSED {
            tracing::warn!(page = %id, "Xendit reported on a page it had refused");
        }

        publish(
            &txn,
            subject_prefix,
            "payment-page.updated",
            page.tenant_id,
            json!({
                "requesting_service": page.requesting_service,
                "reference": page.reference,
                "gateway_payment_id": page.gateway_payment_id,
                "status": page.status,
                "amount": format_amount(&page.amount),
                "currency": page.currency,
                "method": page.method,
                "channel": page.channel,
                "paid_at": page.paid_at,
            }),
        )
        .await?;
        txn.commit().await?;
        Ok(true)
    }
}
