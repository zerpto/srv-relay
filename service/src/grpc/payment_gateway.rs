//! Server for `zerpto.relay.v1.PaymentGatewayService`. The idempotency and
//! status code rules are written in the proto; keep to them.
// `tonic::Status` is what every rpc returns.
#![allow(clippy::result_large_err)]

use loco_rs::{app::AppContext, model::ModelError};
use prost_types::Timestamp;
use reqwest::Url;
use sea_orm::{prelude::Decimal, ColumnTrait, EntityTrait, QueryFilter};
use tonic::{Request, Response, Status};
use uuid::Uuid;
use zerpto_core::{helpers::parse_amount, settings::CoreSettings};
use zerpto_proto::relay::v1::{
    payment_gateway_service_server::PaymentGatewayService, CreatePaymentPageRequest,
    CreatePaymentPageResponse, CreateRefundRequest, CreateRefundResponse, RefundReason,
    RefundStatus,
};

use crate::{
    models::{
        attempt::{Claim, ACCEPTED},
        payment_pages::{self, PageRequest},
        refund_status::RefundOutcome,
        refunds::{self, RefundRequest},
    },
    payments::{
        xendit::{Invoice, NewInvoice, NewRefund, Refund, Xendit},
        xendit_error::XenditError,
    },
};

/// The longest a Xendit invoice can stay open: one year.
const MAX_LIFETIME_SECONDS: i64 = 31_536_000;
/// Keeps an amount inside `numeric(19,2)`.
const MAX_AMOUNT: i64 = 1_000_000_000_000_000;

/// The gRPC service.
pub struct PaymentGateway {
    ctx: AppContext,
}

impl PaymentGateway {
    #[must_use]
    pub fn new(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }
}

fn invalid(message: impl Into<String>) -> Status {
    Status::invalid_argument(message)
}

fn internal(err: &ModelError) -> Status {
    tracing::error!(error = %err, "payment gateway query failed");
    Status::internal("payment gateway query failed")
}

fn unavailable(reason: &str) -> Status {
    tracing::warn!(reason, "Xendit outcome unknown");
    Status::unavailable("the outcome is unknown; repeat the same request later")
}

fn busy() -> Status {
    Status::unavailable("this reference is still being worked on")
}

fn refused() -> Status {
    Status::failed_precondition("the payment provider refused the request")
}

fn reused() -> Status {
    Status::already_exists("this reference was used with different data")
}

fn uuid(field: &str, value: &str) -> Result<Uuid, Status> {
    Uuid::parse_str(value).map_err(|_| invalid(format!("{field} must be a plain UUID")))
}

fn service_name(value: String) -> Result<String, Status> {
    let valid = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    valid
        .then_some(value)
        .ok_or_else(|| invalid("requesting_service must be lowercase letters, digits and `-`"))
}

fn currency(value: String) -> Result<String, Status> {
    (value.len() == 3 && value.chars().all(|c| c.is_ascii_uppercase()))
        .then_some(value)
        .ok_or_else(|| invalid("currency must be an ISO 4217 code"))
}

/// A positive amount Xendit can take. Rupiah has no fraction there; nothing is
/// ever rounded.
fn amount(value: &str, currency: &str) -> Result<Decimal, Status> {
    let amount = parse_amount(value)
        .filter(|amount| *amount > Decimal::ZERO && *amount < Decimal::from(MAX_AMOUNT))
        .ok_or_else(|| invalid("amount must be a decimal greater than zero"))?;
    if currency == "IDR" && !amount.fract().is_zero() {
        return Err(invalid("amount must be whole rupiah"));
    }
    Ok(amount)
}

fn absolute_url(field: &str, value: String) -> Result<String, Status> {
    Url::parse(&value)
        .ok()
        .filter(|url| matches!(url.scheme(), "http" | "https") && url.has_host())
        .map(|_| value)
        .ok_or_else(|| invalid(format!("{field} must be an absolute URL")))
}

fn page_request(request: CreatePaymentPageRequest) -> Result<PageRequest, Status> {
    let currency = currency(request.currency)?;
    if request.description.trim().is_empty() {
        return Err(invalid("description must not be empty"));
    }
    if request.payer_email.as_deref() == Some("") {
        return Err(invalid("payer_email must be absent when unknown"));
    }
    if !(1..=MAX_LIFETIME_SECONDS).contains(&request.lifetime_seconds) {
        return Err(invalid("lifetime_seconds must be between 1 and one year"));
    }
    Ok(PageRequest {
        tenant_id: uuid("tenant_id", &request.tenant_id)?,
        requesting_service: service_name(request.requesting_service)?,
        reference: uuid("reference", &request.reference)?,
        amount: amount(&request.amount, &currency)?,
        currency,
        description: request.description,
        payer_email: request.payer_email,
        success_url: absolute_url("success_url", request.success_url)?,
        cancel_url: absolute_url("cancel_url", request.cancel_url)?,
        lifetime_seconds: request.lifetime_seconds,
    })
}

fn refund_request(request: CreateRefundRequest) -> Result<RefundRequest, Status> {
    let reason = match RefundReason::try_from(request.reason) {
        Ok(RefundReason::RequestedByCustomer) => "REQUESTED_BY_CUSTOMER",
        Ok(RefundReason::Duplicate) => "DUPLICATE",
        Ok(RefundReason::Fraudulent) => "FRAUDULENT",
        Ok(RefundReason::Other) => "OTHERS",
        Ok(RefundReason::Unspecified) | Err(_) => return Err(invalid("reason must be set")),
    };
    if request.gateway_payment_id.is_empty() {
        return Err(invalid("gateway_payment_id must not be empty"));
    }
    let currency = currency(request.currency)?;
    Ok(RefundRequest {
        tenant_id: uuid("tenant_id", &request.tenant_id)?,
        requesting_service: service_name(request.requesting_service)?,
        reference: uuid("reference", &request.reference)?,
        gateway_payment_id: request.gateway_payment_id,
        amount: amount(&request.amount, &currency)?,
        currency,
        reason: reason.to_string(),
    })
}

fn page_response(page: payment_pages::Model) -> Result<CreatePaymentPageResponse, Status> {
    if page.state != ACCEPTED {
        return Err(refused());
    }
    let (Some(gateway_payment_id), Some(payment_url), Some(expires_at)) =
        (page.gateway_payment_id, page.payment_url, page.expires_at)
    else {
        return Err(Status::internal("the stored payment page is incomplete"));
    };
    Ok(CreatePaymentPageResponse {
        gateway_payment_id,
        payment_url,
        expires_at: Some(Timestamp {
            seconds: expires_at.timestamp(),
            nanos: i32::try_from(expires_at.timestamp_subsec_nanos()).unwrap_or(0),
        }),
    })
}

fn refund_response(refund: refunds::Model) -> Result<CreateRefundResponse, Status> {
    if refund.state != ACCEPTED {
        return Err(refused());
    }
    let status = if refund.accepted_status.as_deref() == Some(RefundOutcome::Succeeded.as_str()) {
        RefundStatus::Succeeded
    } else {
        RefundStatus::Pending
    };
    Ok(CreateRefundResponse {
        gateway_refund_id: refund.gateway_refund_id,
        status: status.into(),
    })
}

/// Opens the page at Xendit. Unless this is the first attempt, one an earlier
/// call may have opened is looked for first.
async fn open_invoice(
    xendit: Result<Xendit, XenditError>,
    page: &payment_pages::Model,
    first: bool,
) -> Result<Invoice, XenditError> {
    let xendit = xendit?;
    let external_id = page.id.to_string();
    if !first {
        if let Some(invoice) = xendit.find_invoice(&external_id).await? {
            return Ok(invoice);
        }
    }
    xendit
        .create_invoice(&NewInvoice {
            external_id: &external_id,
            amount: page.amount,
            currency: &page.currency,
            description: &page.description,
            payer_email: page.payer_email.as_deref(),
            success_url: &page.success_url,
            cancel_url: &page.cancel_url,
            lifetime_seconds: page.lifetime_seconds,
        })
        .await
}

/// Asks Xendit for the refund, looking for it first unless this is the first
/// attempt. A failed look-up sends nothing.
async fn send_refund(
    xendit: Result<Xendit, XenditError>,
    refund: &refunds::Model,
    first: bool,
) -> Result<Refund, XenditError> {
    let xendit = xendit?;
    let reference_id = refund.id.to_string();
    if !first {
        if let Some(found) = xendit
            .find_refund(&refund.gateway_payment_id, &reference_id)
            .await?
        {
            return Ok(found);
        }
    }
    xendit
        .create_refund(&NewRefund {
            gateway_payment_id: &refund.gateway_payment_id,
            reference_id: &reference_id,
            amount: refund.amount,
            currency: &refund.currency,
            reason: &refund.reason,
        })
        .await
}

#[tonic::async_trait]
impl PaymentGatewayService for PaymentGateway {
    async fn create_payment_page(
        &self,
        request: Request<CreatePaymentPageRequest>,
    ) -> Result<Response<CreatePaymentPageResponse>, Status> {
        let request = page_request(request.into_inner())?;
        let db = &self.ctx.db;
        // Before anything is stored: without a key nothing can be sent.
        let xendit = Xendit::load(&self.ctx);
        let page = payment_pages::Model::begin(db, &request)
            .await
            .map_err(|err| internal(&err))?
            .ok_or_else(reused)?;
        let claim = payment_pages::Model::claim(db, page.id)
            .await
            .map_err(|err| internal(&err))?;
        let (page, first) = match claim {
            Claim::Mine { row, first } => (row, first),
            Claim::Busy => return Err(busy()),
            Claim::Settled(row) => return page_response(row).map(Response::new),
        };

        let outcome = open_invoice(xendit, &page, first).await;
        match outcome {
            Ok(invoice) => {
                let page = payment_pages::Model::accept(db, page.id, &invoice)
                    .await
                    .map_err(|err| internal(&err))?;
                page_response(page).map(Response::new)
            }
            Err(XenditError::Refused(reason)) => {
                tracing::warn!(reason, page = %page.id, "the payment page was refused");
                page.refuse(db).await.map_err(|err| internal(&err))?;
                Err(refused())
            }
            // Only a first attempt is known to have left nothing behind.
            Err(XenditError::Invalid(reason)) if first => {
                tracing::warn!(reason, page = %page.id, "the payment page request is invalid");
                page.discard(db).await.map_err(|err| internal(&err))?;
                Err(invalid("the payment provider cannot take this request"))
            }
            Err(XenditError::Invalid(reason) | XenditError::Unknown(reason)) => {
                Err(unavailable(&reason))
            }
        }
    }

    async fn create_refund(
        &self,
        request: Request<CreateRefundRequest>,
    ) -> Result<Response<CreateRefundResponse>, Status> {
        let request = refund_request(request.into_inner())?;
        let db = &self.ctx.db;
        let prefix = CoreSettings::load(&self.ctx)
            .map_err(|_| Status::internal("settings are malformed"))?
            .subject_prefix();
        // A payment relay does not know is left to the provider.
        let page = payment_pages::Entity::find()
            .filter(payment_pages::Column::GatewayPaymentId.eq(&request.gateway_payment_id))
            .one(db)
            .await
            .map_err(|err| internal(&err.into()))?;
        if page.is_some_and(|page| {
            page.tenant_id != request.tenant_id
                || page.requesting_service != request.requesting_service
        }) {
            return Err(invalid(
                "gateway_payment_id is not a payment of this caller",
            ));
        }

        let xendit = Xendit::load(&self.ctx);
        let refund = refunds::Model::begin(db, &request)
            .await
            .map_err(|err| internal(&err))?
            .ok_or_else(reused)?;
        let claim = refunds::Model::claim(db, refund.id)
            .await
            .map_err(|err| internal(&err))?;
        let (refund, first) = match claim {
            Claim::Mine { row, first } => (row, first),
            Claim::Busy => return Err(busy()),
            Claim::Settled(row) => return refund_response(row).map(Response::new),
        };

        let outcome = send_refund(xendit, &refund, first).await;
        match outcome {
            Ok(answer)
                if matches!(
                    answer.status.to_uppercase().as_str(),
                    "FAILED" | "CANCELLED"
                ) =>
            {
                refund.refuse(db).await.map_err(|err| internal(&err))?;
                Err(refused())
            }
            Ok(answer) => {
                let succeeded = answer.status.eq_ignore_ascii_case("SUCCEEDED");
                let refund = refunds::Model::accept(db, &prefix, refund.id, answer.id, succeeded)
                    .await
                    .map_err(|err| internal(&err))?;
                refund_response(refund).map(Response::new)
            }
            Err(XenditError::Refused(reason)) => {
                tracing::warn!(reason, refund = %refund.id, "the refund was refused");
                refund.refuse(db).await.map_err(|err| internal(&err))?;
                Err(refused())
            }
            Err(XenditError::Invalid(reason)) if first => {
                tracing::warn!(reason, refund = %refund.id, "the refund request is invalid");
                refund.discard(db).await.map_err(|err| internal(&err))?;
                Err(invalid("the payment provider cannot take this request"))
            }
            Err(XenditError::Invalid(reason) | XenditError::Unknown(reason)) => {
                Err(unavailable(&reason))
            }
        }
    }
}
