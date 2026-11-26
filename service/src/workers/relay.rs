//! The jobs other services queue with `zerpto_core::relay::RelayMessage`.

use loco_rs::{prelude::*, Error};
use serde::de::DeserializeOwned;
use zerpto_core::relay::RelayMessage;

use crate::mailers::auth::AuthMailer;

/// The class name and the queue are `zerpto-core`'s contract with the senders.
pub struct RelayWorker {
    pub ctx: AppContext,
}

#[async_trait]
impl BackgroundWorker<RelayMessage> for RelayWorker {
    fn queue() -> Option<String> {
        Some("relay".to_string())
    }

    fn build(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }

    /// Hands the message to the mailer for its template. Anything it cannot
    /// deliver is an error, so the job is kept as failed and never dropped.
    ///
    /// `data` holds tokens and codes: never log it or put it in an error.
    async fn perform(&self, message: RelayMessage) -> Result<()> {
        if message.channel != "email" {
            return Err(Error::string(&format!(
                "unsupported channel `{}` for `{}`",
                message.channel, message.template
            )));
        }
        let to = message.recipient.as_str();
        match message.template.as_str() {
            "auth.verify_email" => {
                AuthMailer::verify_email(&self.ctx, to, &data(&message)?).await?;
            }
            "auth.reset_password" => {
                AuthMailer::reset_password(&self.ctx, to, &data(&message)?).await?;
            }
            "auth.invitation" => {
                AuthMailer::invitation(&self.ctx, to, &data(&message)?).await?;
            }
            template => {
                return Err(Error::string(&format!("unknown template `{template}`")));
            }
        }
        tracing::info!(template = %message.template, "relay message handed to the mailer");
        Ok(())
    }
}

/// The values a template needs. The parse error is dropped, as it can quote them.
fn data<T: DeserializeOwned>(message: &RelayMessage) -> Result<T> {
    serde_json::from_value(message.data.clone())
        .map_err(|_| Error::string(&format!("incomplete data for `{}`", message.template)))
}
