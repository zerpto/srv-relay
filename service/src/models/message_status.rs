//! Where sending a message has got to (`messages.status`).

/// Received, not tried yet.
pub const QUEUED: &str = "queued";
/// An attempt is running.
pub const SENDING: &str = "sending";
/// The mail server accepted it. Final.
pub const SENT: &str = "sent";
/// An attempt failed; another is planned at `next_attempt_at`.
pub const RETRYING: &str = "retrying";
/// It will not be sent. Final.
pub const FAILED: &str = "failed";

/// Every status, for checking a filter.
pub const ALL: [&str; 5] = [QUEUED, SENDING, SENT, RETRYING, FAILED];
