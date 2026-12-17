//! One attempt at sending a logged message: claim it, send it, record how it
//! went (`models::messages`).

use loco_rs::prelude::*;
use serde::de::DeserializeOwned;
use serde_json::Value;

use super::{
    auth::AuthMailer,
    delivery_error::DeliveryError,
};
use crate::models::messages::{self, Claimed};

/// Tries to send message `id` once, if an attempt is due and no other run
/// holds it, and records the outcome. A refused or failed send is recorded,
/// not returned: only a database error is.
///
/// # Errors
///
/// When the message log cannot be read or written.
pub async fn deliver(ctx: &AppContext, subject_prefix: &str, id: Uuid) -> Result<()> {
    let Some(claimed) = messages::Model::claim(&ctx.db, id).await? else {
        return Ok(());
    };
    let outcome = send(ctx, &claimed).await;
    let message = messages::Model::finish(&ctx.db, subject_prefix, claimed, outcome).await?;
    tracing::info!(
        message_id = %message.id,
        template = %message.template,
        status = %message.status,
        attempts = message.attempts,
        error_code = message.last_error_code.as_deref().unwrap_or_default(),
        "relay message attempt finished"
    );
    Ok(())
}

/// Renders and sends the message with the mailer for its template.
///
/// `payload` holds tokens and codes: never log it or put it in an error.
async fn send(ctx: &AppContext, claimed: &Claimed) -> Result<(), DeliveryError> {
    let message = &claimed.message;
    if message.channel != "email" {
        return Err(DeliveryError::unsupported_channel(&message.channel));
    }
    let to = message.recipient.as_str();
    let template = message.template.as_str();
    let payload = message.payload.as_ref();
    let sent = match template {
        "auth.verify_email" => AuthMailer::verify_email(ctx, to, &data(template, payload)?).await,
        "auth.reset_password" => {
            AuthMailer::reset_password(ctx, to, &data(template, payload)?).await
        }
        "auth.invitation" => AuthMailer::invitation(ctx, to, &data(template, payload)?).await,
        _ => return Err(DeliveryError::unknown_template(template)),
    };
    sent.map_err(|err| DeliveryError::from_send(&err))
}

/// The values a template needs.
fn data<T: DeserializeOwned>(template: &str, payload: Option<&Value>) -> Result<T, DeliveryError> {
    payload
        .and_then(|payload| serde_json::from_value(payload.clone()).ok())
        .ok_or_else(|| DeliveryError::invalid_data(template))
}
