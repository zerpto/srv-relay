//! What a Xendit callback body says. Xendit defines it, so every field is
//! optional.

use chrono::{DateTime, Utc};
use serde_json::Value;
use uuid::Uuid;

use crate::models::{payment_status::PaymentStatus, refund_status::RefundOutcome};

/// A callback that may change something here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// About a payment page: `external_id` and `status` at the top level.
    Payment {
        /// Our id of the page.
        id: Uuid,
        gateway_payment_id: Option<String>,
        status: PaymentStatus,
        method: Option<String>,
        channel: Option<String>,
        paid_at: Option<DateTime<Utc>>,
    },
    /// About a refund: `event` and `data`.
    Refund {
        /// Our id of the refund.
        id: Uuid,
        gateway_refund_id: Option<String>,
        outcome: RefundOutcome,
    },
}

/// Xendit's payment method names, as the platform's `method` values.
#[must_use]
pub fn method(xendit: &str) -> &'static str {
    match xendit.to_uppercase().as_str() {
        "EWALLET" => "ewallet",
        "QR_CODE" | "QRIS" => "qris",
        "BANK_TRANSFER" | "VIRTUAL_ACCOUNT" => "virtual_account",
        "CREDIT_CARD" | "CARD" => "card",
        "DIRECT_DEBIT" => "direct_debit",
        _ => "other",
    }
}

fn text(body: &Value, key: &str) -> Option<String> {
    body.get(key)
        .and_then(Value::as_str)
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

impl Report {
    /// `None` for a body that needs nothing done: another kind of event, a
    /// status that changes nothing, or a reference that cannot be ours.
    #[must_use]
    pub fn parse(body: &Value) -> Option<Self> {
        if let Some(event) = text(body, "event") {
            if !event.starts_with("refund.") {
                return None;
            }
            let data = body.get("data")?;
            let outcome = match text(data, "status")?.to_uppercase().as_str() {
                "SUCCEEDED" => RefundOutcome::Succeeded,
                "FAILED" | "CANCELLED" => RefundOutcome::Failed,
                _ => return None,
            };
            return Some(Self::Refund {
                id: Uuid::parse_str(&text(data, "reference_id")?).ok()?,
                gateway_refund_id: text(data, "id"),
                outcome,
            });
        }
        let status = match text(body, "status")?.to_uppercase().as_str() {
            "PAID" | "SETTLED" => PaymentStatus::Paid,
            "EXPIRED" => PaymentStatus::Expired,
            "FAILED" => PaymentStatus::Failed,
            _ => return None,
        };
        Some(Self::Payment {
            id: Uuid::parse_str(&text(body, "external_id")?).ok()?,
            gateway_payment_id: text(body, "id"),
            status,
            method: text(body, "payment_method").map(|m| method(&m).to_string()),
            channel: text(body, "payment_channel"),
            paid_at: text(body, "paid_at")
                .and_then(|t| DateTime::parse_from_rfc3339(&t).ok())
                .map(|t| t.with_timezone(&Utc)),
        })
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    const ID: &str = "0192fb40-2a5c-7e91-b4d7-6c3f8a1e0d52";

    #[test]
    fn a_paid_page_is_read() {
        let report = Report::parse(&json!({
            "id": "6650", "external_id": ID, "status": "SETTLED",
            "payment_method": "EWALLET", "payment_channel": "OVO",
        }));
        assert!(matches!(
            report,
            Some(Report::Payment { status: PaymentStatus::Paid, method: Some(m), .. }) if m == "ewallet"
        ));
    }

    #[test]
    fn a_failed_refund_is_read() {
        let report = Report::parse(&json!({
            "event": "refund.failed",
            "data": { "id": "rfd-1", "reference_id": ID, "status": "FAILED" },
        }));
        assert!(matches!(
            report,
            Some(Report::Refund {
                outcome: RefundOutcome::Failed,
                ..
            })
        ));
    }

    #[test]
    fn other_events_need_nothing_done() {
        for body in [
            json!({ "event": "payment_method.activated", "data": {} }),
            json!({ "external_id": ID, "status": "PENDING" }),
            json!({ "external_id": "not-ours", "status": "PAID" }),
            json!({}),
        ] {
            assert_eq!(Report::parse(&body), None);
        }
    }

    #[test]
    fn xendit_methods_map_to_the_platform_values() {
        assert_eq!(method("qris"), "qris");
        assert_eq!(method("BANK_TRANSFER"), "virtual_account");
        assert_eq!(method("CREDIT_CARD"), "card");
        assert_eq!(method("RETAIL_OUTLET"), "other");
    }
}
