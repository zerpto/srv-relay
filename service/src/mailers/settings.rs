use serde::Deserialize;

/// The `settings.mail` block.
#[derive(Debug, Clone, Deserialize)]
pub struct MailSettings {
    /// The sender of every message (`MAIL_FROM`), e.g.
    /// `Zerpto <no-reply@example.com>`.
    #[serde(default = "default_from")]
    pub from: String,
}

impl Default for MailSettings {
    fn default() -> Self {
        Self {
            from: default_from(),
        }
    }
}

fn default_from() -> String {
    "Zerpto <no-reply@zerpto.local>".to_string()
}
