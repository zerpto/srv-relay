use chrono::{Duration, Utc};
use loco_rs::{prelude::*, task::Vars};

use crate::models::messages;

/// How long the log is kept when `days:` is not given.
const DEFAULT_DAYS: i64 = 90;

/// Deletes logged messages, and their attempts, older than `days:` days.
pub struct MessagesCleanup;

#[async_trait]
impl Task for MessagesCleanup {
    fn task(&self) -> TaskInfo {
        TaskInfo {
            name: "relay:messages-cleanup".to_string(),
            detail: "Deletes logged relay messages older than the retention.\nUsage:\ncargo loco task relay:messages-cleanup days:90".to_string(),
        }
    }

    async fn run(&self, ctx: &AppContext, vars: &Vars) -> Result<()> {
        let days = match vars.cli_arg("days") {
            Ok(days) => days
                .parse::<i64>()
                .ok()
                .filter(|days| *days > 0)
                .ok_or_else(|| Error::string("`days` must be a whole number above 0"))?,
            Err(_) => DEFAULT_DAYS,
        };
        let deleted =
            messages::Model::delete_created_before(&ctx.db, Utc::now() - Duration::days(days))
                .await?;
        tracing::info!(deleted, days, "relay message log cleaned up");
        Ok(())
    }
}
