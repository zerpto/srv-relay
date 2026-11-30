use loco_rs::prelude::*;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use zerpto_core::settings::CoreSettings;

use crate::models::xendit_callbacks;

/// Which stored callback to apply.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct XenditCallbackArgs {
    pub id: Uuid,
}

/// Applies a stored Xendit callback. A job that fails is picked up again by
/// the `xendit:callbacks` task.
pub struct XenditCallbackWorker {
    pub ctx: AppContext,
}

#[async_trait]
impl BackgroundWorker<XenditCallbackArgs> for XenditCallbackWorker {
    fn build(ctx: &AppContext) -> Self {
        Self { ctx: ctx.clone() }
    }

    async fn perform(&self, args: XenditCallbackArgs) -> Result<()> {
        let prefix = CoreSettings::load(&self.ctx)?.subject_prefix();
        xendit_callbacks::Model::process(&self.ctx.db, &prefix, args.id).await?;
        Ok(())
    }
}
