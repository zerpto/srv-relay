use chrono::Utc;
use loco_rs::{prelude::*, task::Vars};
use zerpto_core::settings::CoreSettings;

use crate::{mailers::delivery::deliver, models::messages};

/// The most messages one run tries.
const BATCH: u64 = 200;

/// Makes the attempts that are due: retries whose time has come, attempts
/// whose run stopped, and jobs received but never started.
pub struct RelayRetry;

#[async_trait]
impl Task for RelayRetry {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "relay:retry".to_string(),
            detail: "Sends the relay messages whose next attempt is due.\nUsage:\ncargo loco task relay:retry".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let prefix = CoreSettings::load(ctx)?.subject_prefix();
        let mut failed = 0;
        for id in messages::Model::due(&ctx.db, Utc::now(), BATCH).await? {
            if let Err(err) = deliver(ctx, &prefix, id).await {
                tracing::error!(error = %err, message_id = %id, "could not retry a relay message");
                failed += 1;
            }
        }
        if failed > 0 {
            return Err(Error::string(&format!(
                "{failed} relay messages could not be retried"
            )));
        }
        Ok(())
    }
}
