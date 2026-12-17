//! The `auth.*` messages of the IAM service.
//!
//! Each struct is what IAM sends as the message's `data`. Add only optional
//! fields. Templates are not auto-escaped (their names end in `.t`), so every
//! value in an `html.t` goes through `escape_html`.

use include_dir::{include_dir, Dir};
use loco_rs::{
    mailer::{self, Mailer},
    prelude::*,
};
use serde::{Deserialize, Serialize};
use zerpto_core::settings::CoreSettings;

use super::settings::MailSettings;

static VERIFY_EMAIL: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/src/mailers/auth/verify_email");
static RESET_PASSWORD: Dir<'_> =
    include_dir!("$CARGO_MANIFEST_DIR/src/mailers/auth/reset_password");
static INVITATION: Dir<'_> = include_dir!("$CARGO_MANIFEST_DIR/src/mailers/auth/invitation");

/// `auth.verify_email`
#[derive(Debug, Deserialize, Serialize)]
pub struct VerifyEmail {
    pub name: String,
    pub verify_url: String,
}

/// `auth.reset_password`
#[derive(Debug, Deserialize, Serialize)]
pub struct ResetPassword {
    pub name: String,
    pub reset_url: String,
}

/// `auth.invitation`
#[derive(Debug, Deserialize, Serialize)]
pub struct Invitation {
    pub company: String,
    pub accept_url: String,
    pub expires_in_days: i64,
}

pub struct AuthMailer;

impl Mailer for AuthMailer {}

impl AuthMailer {
    /// # Errors
    ///
    /// When the message cannot be rendered or the mail server refuses it.
    pub async fn verify_email(ctx: &AppContext, to: &str, data: &VerifyEmail) -> Result<()> {
        Self::send(ctx, to, &VERIFY_EMAIL, serde_json::to_value(data)?).await
    }

    /// # Errors
    ///
    /// When the message cannot be rendered or the mail server refuses it.
    pub async fn reset_password(ctx: &AppContext, to: &str, data: &ResetPassword) -> Result<()> {
        Self::send(ctx, to, &RESET_PASSWORD, serde_json::to_value(data)?).await
    }

    /// # Errors
    ///
    /// When the message cannot be rendered or the mail server refuses it.
    pub async fn invitation(ctx: &AppContext, to: &str, data: &Invitation) -> Result<()> {
        Self::send(ctx, to, &INVITATION, serde_json::to_value(data)?).await
    }

    /// Renders the templates and sends the mail now, so the caller learns the
    /// mail server's answer (`mail_template` would only queue it).
    async fn send(
        ctx: &AppContext,
        to: &str,
        templates: &Dir<'_>,
        locals: serde_json::Value,
    ) -> Result<()> {
        let settings: MailSettings = CoreSettings::section(ctx, "mail")?;
        Self::mail_template_now(
            ctx,
            templates,
            mailer::Args {
                from: Some(settings.from),
                to: to.to_string(),
                locals,
                ..Default::default()
            },
        )
        .await
    }
}
