//! The jobs other services queue with `zerpto_core::relay::RelayMessage`.

use loco_rs::prelude::*;
use zerpto_core::{relay::RelayMessage, settings::CoreSettings};

use crate::{mailers::delivery::deliver, models::messages};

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

    /// Records the message in the log, then makes the first attempt. How it
    /// went is in the log (`messages`, `message_attempts`), and a failure
    /// worth retrying is retried by the `relay:retry` task: the Redis queue
    /// retries nothing. The job fails only when the log cannot be written.
    ///
    /// `data` holds tokens and codes: never log it or put it in an error.
    async fn perform(&self, job: RelayMessage) -> Result<()> {
        let prefix = CoreSettings::load(&self.ctx)?.subject_prefix();
        let message = messages::Model::receive(&self.ctx.db, &job).await?;
        deliver(&self.ctx, &prefix, message.id).await
    }
}
