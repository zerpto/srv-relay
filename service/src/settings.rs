use loco_rs::prelude::*;
use serde::Deserialize;

/// This service's own part of the `settings:` block of `config/*.yaml`.
/// Shared parts are `zerpto_core::settings::CoreSettings`.
#[derive(Debug, Default, Deserialize)]
pub struct Settings {
    #[serde(default)]
    pub xendit: XenditSettings,
}

/// The platform's Xendit account. The secrets come from the environment only.
#[derive(Deserialize)]
pub struct XenditSettings {
    /// API root (`XENDIT_BASE_URL`); only tests change it.
    #[serde(default = "default_base_url")]
    pub base_url: String,
    /// `XENDIT_SECRET_API_KEY`.
    #[serde(default)]
    pub secret_api_key: String,
    /// The token Xendit sends in `X-CALLBACK-TOKEN` (`XENDIT_CALLBACK_TOKEN`).
    #[serde(default)]
    pub callback_token: String,
}

/// Never prints the secrets.
impl std::fmt::Debug for XenditSettings {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("XenditSettings")
            .field("base_url", &self.base_url)
            .finish_non_exhaustive()
    }
}

fn default_base_url() -> String {
    "https://api.xendit.co".to_string()
}

impl Default for XenditSettings {
    fn default() -> Self {
        Self {
            base_url: default_base_url(),
            secret_api_key: String::new(),
            callback_token: String::new(),
        }
    }
}

impl Settings {
    /// # Errors
    ///
    /// When the `settings:` block is missing or malformed.
    pub fn load(ctx: &AppContext) -> Result<Self> {
        ctx.config.settings()
    }
}
