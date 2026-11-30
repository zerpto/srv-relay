//! How far a request to Xendit has got, shared by payment pages and refunds.

use chrono::Duration;

/// Stored, and perhaps sent: the outcome is not known.
pub const REQUESTED: &str = "requested";
/// Xendit took it.
pub const ACCEPTED: &str = "accepted";
/// Xendit refused it. Final.
pub const REFUSED: &str = "refused";

/// How long one call owns an attempt. Longer than the HTTP timeout, so two
/// calls to Xendit for one attempt never run at once.
#[must_use]
pub const fn lease() -> Duration {
    Duration::seconds(60)
}

/// Whether the caller may now talk to Xendit about an attempt.
#[derive(Debug)]
pub enum Claim<M> {
    /// Yes. `first` is false when an earlier call may have reached Xendit.
    Mine { row: M, first: bool },
    /// Another call is working on it.
    Busy,
    /// It has already ended: read the row's `state`.
    Settled(M),
}
