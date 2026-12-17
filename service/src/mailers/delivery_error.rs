//! Why an attempt to send a message failed, and whether to try again.
//!
//! The codes are part of the REST contract (`RelayMessageAttempt.error_code`)
//! and of the `message.updated` event: add codes, never rename one.

use loco_rs::Error;

/// The mail server could not be reached (connection, TLS, timeout, no mailer).
pub const UNREACHABLE: &str = "unreachable";
/// The mail server answered 4xx: try later.
pub const REJECTED_TEMPORARILY: &str = "rejected_temporarily";
/// The mail server answered 5xx: it refused the message or the address.
pub const REJECTED: &str = "rejected";
/// No mailer knows the template.
pub const UNKNOWN_TEMPLATE: &str = "unknown_template";
/// The channel is not one relay sends on.
pub const UNSUPPORTED_CHANNEL: &str = "unsupported_channel";
/// The message's values or address do not fit the template.
pub const INVALID_DATA: &str = "invalid_data";

/// The longest `message` kept: a server's answer is short; anything longer is
/// noise.
const MAX_MESSAGE: usize = 500;

/// A failed attempt. `message` never holds the message's `data`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeliveryError {
    pub code: &'static str,
    pub message: String,
}

impl DeliveryError {
    fn new(code: &'static str, message: impl Into<String>) -> Self {
        let mut message: String = message.into();
        if message.len() > MAX_MESSAGE {
            let mut end = MAX_MESSAGE;
            while !message.is_char_boundary(end) {
                end -= 1;
            }
            message.truncate(end);
        }
        Self { code, message }
    }

    #[must_use]
    pub fn unsupported_channel(channel: &str) -> Self {
        Self::new(
            UNSUPPORTED_CHANNEL,
            format!("relay does not send over `{channel}`"),
        )
    }

    #[must_use]
    pub fn unknown_template(template: &str) -> Self {
        Self::new(UNKNOWN_TEMPLATE, format!("no template `{template}`"))
    }

    /// The parse error is dropped, as it can quote the values.
    #[must_use]
    pub fn invalid_data(template: &str) -> Self {
        Self::new(INVALID_DATA, format!("incomplete data for `{template}`"))
    }

    /// Sorts an error from rendering or sending a mail.
    #[must_use]
    pub fn from_send(err: &Error) -> Self {
        match err {
            Error::Smtp(smtp) if smtp.is_permanent() => Self::new(REJECTED, smtp.to_string()),
            Error::Smtp(smtp) if smtp.is_transient() => {
                Self::new(REJECTED_TEMPORARILY, smtp.to_string())
            }
            Error::Smtp(smtp) => Self::new(UNREACHABLE, smtp.to_string()),
            // The address does not parse, or the mail cannot be built from it.
            Error::ParseAddress(_) | Error::EmailSender(_) => {
                Self::new(INVALID_DATA, "the mail could not be built for this address")
            }
            // A template that does not render with these values. Tera's error
            // names the template, not the values.
            Error::Tera(_) => Self::new(INVALID_DATA, "the template could not be rendered"),
            // No mailer configured, the test stub refusing, and anything else
            // that may pass once the service is fixed.
            other => Self::new(UNREACHABLE, other.to_string()),
        }
    }

    /// Whether another attempt may succeed.
    #[must_use]
    pub fn retryable(&self) -> bool {
        self.code == UNREACHABLE || self.code == REJECTED_TEMPORARILY
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_server_trouble_is_retried() {
        assert!(DeliveryError::from_send(&Error::Message("no mailer".into())).retryable());
        assert!(!DeliveryError::unknown_template("x").retryable());
        assert!(!DeliveryError::unsupported_channel("sms").retryable());
        assert!(!DeliveryError::invalid_data("x").retryable());
    }

    #[test]
    fn long_answers_are_cut() {
        let err = DeliveryError::from_send(&Error::Message("é".repeat(400)));
        assert!(err.message.len() <= MAX_MESSAGE);
    }
}
