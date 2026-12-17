//! What a tenant's message list is narrowed to.

use chrono::{DateTime, Utc};

/// Every field is optional; the request layer has checked the values.
#[derive(Debug, Default, Clone)]
pub struct MessageFilter {
    pub status: Option<String>,
    pub channel: Option<String>,
    pub template: Option<String>,
    pub created_after: Option<DateTime<Utc>>,
    pub created_before: Option<DateTime<Utc>>,
}
