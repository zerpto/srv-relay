//! The Xendit Invoice and Refund APIs. Request and response bodies are never
//! logged: they hold payer data.

use std::time::Duration;

use chrono::{DateTime, Utc};
use loco_rs::app::AppContext;
use reqwest::{RequestBuilder, Url};
use sea_orm::prelude::Decimal;
use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

use super::xendit_error::XenditError;
use crate::settings::{Settings, XenditSettings};

/// Shorter than the lease on an attempt (`models::lease`), so a call has ended
/// before another one may take the attempt over.
const TIMEOUT: Duration = Duration::from_secs(20);

/// A hosted payment page (Xendit calls it an invoice).
#[derive(Debug, Clone, Deserialize)]
pub struct Invoice {
    pub id: String,
    pub invoice_url: String,
    pub expiry_date: DateTime<Utc>,
}

/// A refund Xendit knows about.
#[derive(Debug, Clone, Deserialize)]
pub struct Refund {
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub reference_id: Option<String>,
    #[serde(default)]
    pub status: String,
}

#[derive(Deserialize)]
struct Refunds {
    data: Vec<Refund>,
}

/// What a new payment page asks for.
#[derive(Debug)]
pub struct NewInvoice<'a> {
    /// Our id of the attempt; Xendit echoes it as `external_id`.
    pub external_id: &'a str,
    pub amount: Decimal,
    pub currency: &'a str,
    pub description: &'a str,
    pub payer_email: Option<&'a str>,
    pub success_url: &'a str,
    pub cancel_url: &'a str,
    pub lifetime_seconds: i64,
}

/// What a new refund asks for.
#[derive(Debug)]
pub struct NewRefund<'a> {
    pub gateway_payment_id: &'a str,
    /// Our id of the refund; Xendit echoes it as `reference_id`.
    pub reference_id: &'a str,
    pub amount: Decimal,
    pub currency: &'a str,
    pub reason: &'a str,
}

/// An amount as the JSON number Xendit takes; money stays a `Decimal`
/// everywhere else.
fn amount_as_number(amount: Decimal) -> Result<Value, XenditError> {
    serde_json::from_str(&amount.normalize().to_string())
        .map_err(|_| XenditError::Invalid("the amount is not a number".to_string()))
}

fn invoice_payload(invoice: &NewInvoice<'_>) -> Result<Value, XenditError> {
    let mut payload = json!({
        "external_id": invoice.external_id,
        "amount": amount_as_number(invoice.amount)?,
        "currency": invoice.currency,
        "description": invoice.description,
        "success_redirect_url": invoice.success_url,
        "failure_redirect_url": invoice.cancel_url,
        "invoice_duration": invoice.lifetime_seconds,
    });
    if let Some(email) = invoice.payer_email {
        payload["payer_email"] = json!(email);
    }
    Ok(payload)
}

/// A client for the platform's Xendit account.
#[derive(Debug)]
pub struct Xendit {
    settings: XenditSettings,
    http: reqwest::Client,
}

impl Xendit {
    /// # Errors
    ///
    /// `Unknown` when no secret key is configured or the client cannot be
    /// built. Nothing has been sent.
    pub fn load(ctx: &AppContext) -> Result<Self, XenditError> {
        let settings = Settings::load(ctx)
            .map_err(|err| XenditError::Unknown(err.to_string()))?
            .xendit;
        if settings.secret_api_key.is_empty() {
            return Err(XenditError::Unknown(
                "XENDIT_SECRET_API_KEY is not set".to_string(),
            ));
        }
        let http = reqwest::Client::builder()
            .timeout(TIMEOUT)
            .build()
            .map_err(|err| XenditError::Unknown(err.to_string()))?;
        Ok(Self { settings, http })
    }

    /// # Errors
    ///
    /// When the base address is malformed.
    fn url(&self, path: &str, query: &[(&str, &str)]) -> Result<Url, XenditError> {
        let base = self.settings.base_url.trim_end_matches('/');
        let mut url = Url::parse(&format!("{base}{path}"))
            .map_err(|err| XenditError::Unknown(err.to_string()))?;
        if !query.is_empty() {
            url.query_pairs_mut().extend_pairs(query);
        }
        Ok(url)
    }

    async fn send<T: DeserializeOwned>(&self, request: RequestBuilder) -> Result<T, XenditError> {
        let response = request
            // Basic auth: the secret key is the username, the password is empty.
            .basic_auth(&self.settings.secret_api_key, Some(""))
            .send()
            .await
            .map_err(|err| XenditError::Unknown(err.without_url().to_string()))?;
        let status = response.status();
        let body = response
            .bytes()
            .await
            .map_err(|err| XenditError::Unknown(err.without_url().to_string()))?;
        if !status.is_success() {
            let code = serde_json::from_slice::<Value>(&body)
                .ok()
                .and_then(|body| body["error_code"].as_str().map(str::to_string))
                .unwrap_or_default();
            return Err(XenditError::from_response(status.as_u16(), &code));
        }
        serde_json::from_slice(&body)
            .map_err(|_| XenditError::Unknown("Xendit sent an unreadable answer".to_string()))
    }

    /// # Errors
    ///
    /// See [`XenditError`].
    pub async fn create_invoice(&self, invoice: &NewInvoice<'_>) -> Result<Invoice, XenditError> {
        let url = self.url("/v2/invoices", &[])?;
        let payload = invoice_payload(invoice)?;
        self.send(self.http.post(url).json(&payload)).await
    }

    /// The page already opened for `external_id`, if any.
    ///
    /// # Errors
    ///
    /// See [`XenditError`].
    pub async fn find_invoice(&self, external_id: &str) -> Result<Option<Invoice>, XenditError> {
        let url = self.url("/v2/invoices", &[("external_id", external_id)])?;
        let found: Vec<Invoice> = self.send(self.http.get(url)).await?;
        Ok(found.into_iter().next())
    }

    /// # Errors
    ///
    /// See [`XenditError`].
    pub async fn create_refund(&self, refund: &NewRefund<'_>) -> Result<Refund, XenditError> {
        let url = self.url("/refunds", &[])?;
        let payload = json!({
            "invoice_id": refund.gateway_payment_id,
            "reference_id": refund.reference_id,
            "amount": amount_as_number(refund.amount)?,
            "currency": refund.currency,
            "reason": refund.reason,
        });
        self.send(
            self.http
                .post(url)
                .header("idempotency-key", refund.reference_id)
                .json(&payload),
        )
        .await
    }

    /// The refund already made with `reference_id`, if any.
    ///
    /// # Errors
    ///
    /// See [`XenditError`].
    pub async fn find_refund(
        &self,
        gateway_payment_id: &str,
        reference_id: &str,
    ) -> Result<Option<Refund>, XenditError> {
        let url = self.url(
            "/refunds",
            &[("invoice_id", gateway_payment_id), ("limit", "100")],
        )?;
        let found: Refunds = self.send(self.http.get(url)).await?;
        Ok(found
            .data
            .into_iter()
            .find(|refund| refund.reference_id.as_deref() == Some(reference_id)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn invoice(email: Option<&'static str>) -> NewInvoice<'static> {
        NewInvoice {
            external_id: "0192fb40-2a5c-7e91-b4d7-6c3f8a1e0d52",
            amount: Decimal::new(28_000_000, 2),
            currency: "IDR",
            description: "Zerpto subscription invoice SUB-2026-00031",
            payer_email: email,
            success_url: "https://app.zerpto.com/billing?payment=success",
            cancel_url: "https://app.zerpto.com/billing?payment=cancelled",
            lifetime_seconds: 86_400,
        }
    }

    #[test]
    fn the_request_carries_our_reference_and_a_whole_amount() {
        let payload = invoice_payload(&invoice(None)).unwrap();
        assert_eq!(
            payload["external_id"],
            "0192fb40-2a5c-7e91-b4d7-6c3f8a1e0d52"
        );
        assert_eq!(payload["amount"], json!(280_000));
        assert_eq!(payload["invoice_duration"], 86_400);
        assert!(payload.get("payer_email").is_none());
    }

    #[test]
    fn the_payer_email_is_sent_when_known() {
        let payload = invoice_payload(&invoice(Some("owner@example.com"))).unwrap();
        assert_eq!(payload["payer_email"], "owner@example.com");
    }
}
