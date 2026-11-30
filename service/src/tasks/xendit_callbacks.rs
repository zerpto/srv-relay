use chrono::{Duration, Utc};
use loco_rs::{prelude::*, task::Vars};
use zerpto_core::settings::CoreSettings;

use crate::models::xendit_callbacks;

/// The most callbacks one run applies.
const BATCH: u64 = 500;

/// Applies the Xendit callbacks whose job never finished. Xendit was answered
/// `200` for them and will not send them again.
pub struct XenditCallbacks;

#[async_trait]
impl Task for XenditCallbacks {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "xendit:callbacks".to_string(),
            detail: "Applies stored Xendit callbacks that are still unprocessed.\nUsage:\ncargo loco task xendit:callbacks".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, _vars: &Vars) -> Result<()> {
        let prefix = CoreSettings::load(ctx)?.subject_prefix();
        // Newer ones may still be waiting in the queue.
        let before = Utc::now() - Duration::minutes(2);
        let mut failed = 0;
        for callback in xendit_callbacks::Model::unprocessed(&ctx.db, before, BATCH).await? {
            if let Err(err) =
                xendit_callbacks::Model::process(&ctx.db, &prefix, callback.id).await
            {
                tracing::error!(error = %err, callback = %callback.id, "could not apply a Xendit callback");
                failed += 1;
            }
        }
        if failed > 0 {
            return Err(Error::string(&format!(
                "{failed} Xendit callbacks could not be applied"
            )));
        }
        Ok(())
    }
}
