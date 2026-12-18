//! The query string of `GET /v1/relay/messages`.

use serde::Deserialize;
use zerpto_core::http::{filters::QueryParam, problem::Problem};

use crate::models::{message_filter::MessageFilter, message_status};

/// `?status=`, `?channel=`, `?template=`, `?created_after=`, `?created_before=`.
/// Paging is read separately (`Paging`).
#[derive(Debug, Default, Deserialize)]
pub struct MessageQuery {
    pub status: Option<String>,
    pub channel: Option<String>,
    pub template: Option<String>,
    pub created_after: Option<String>,
    pub created_before: Option<String>,
}

/// An empty value filters nothing.
fn given(value: Option<&String>) -> Option<String> {
    value
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .map(str::to_string)
}

impl MessageQuery {
    /// # Errors
    ///
    /// `400` for an unknown status or a malformed timestamp.
    pub fn into_filter(self) -> Result<MessageFilter, Problem> {
        let status = given(self.status.as_ref());
        if let Some(status) = &status {
            if !message_status::ALL.contains(&status.as_str()) {
                return Err(Problem::bad_request(
                    "invalid_status",
                    format!(
                        "`status` must be one of {}.",
                        message_status::ALL.join(", ")
                    ),
                )
                .field("status"));
            }
        }
        Ok(MessageFilter {
            status,
            channel: given(self.channel.as_ref()),
            template: given(self.template.as_ref()),
            created_after: QueryParam::new(
                self.created_after.as_deref(),
                "created_after",
                "invalid_created_after",
            )
            .timestamp()?,
            created_before: QueryParam::new(
                self.created_before.as_deref(),
                "created_before",
                "invalid_created_before",
            )
            .timestamp()?,
        })
    }
}
