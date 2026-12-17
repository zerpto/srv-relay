//! The message log (`RelayMessage`, `RelayMessageDetail` and
//! `RelayMessageAttempt` in `contract.openapi`). Never the message's content.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use ts_rs::TS;
use zerpto_core::http::ids::ApiIds;

use crate::{
    http::ids::MESSAGE,
    models::{message_attempts, messages},
};

#[derive(Debug, Serialize, Deserialize, TS)]
pub struct Message {
    pub id: String,
    pub channel: String,
    pub template: String,
    pub recipient: String,
    pub source_service: Option<String>,
    pub status: String,
    pub attempts: i32,
    pub last_error_code: Option<String>,
    #[ts(type = "string | null")]
    pub next_attempt_at: Option<DateTime<Utc>>,
    #[ts(type = "string | null")]
    pub sent_at: Option<DateTime<Utc>>,
    #[ts(type = "string")]
    pub created_at: DateTime<Utc>,
    #[ts(type = "string")]
    pub updated_at: DateTime<Utc>,
}

impl Message {
    #[must_use]
    pub fn new(message: &messages::Model) -> Self {
        Self {
            id: ApiIds::new(MESSAGE).encode(&message.id),
            channel: message.channel.clone(),
            template: message.template.clone(),
            recipient: message.recipient.clone(),
            source_service: message.source_service.clone(),
            status: message.status.clone(),
            attempts: message.attempts,
            last_error_code: message.last_error_code.clone(),
            next_attempt_at: message.next_attempt_at.map(|at| at.with_timezone(&Utc)),
            sent_at: message.sent_at.map(|at| at.with_timezone(&Utc)),
            created_at: message.created_at.with_timezone(&Utc),
            updated_at: message.updated_at.with_timezone(&Utc),
        }
    }
}

#[derive(Debug, Serialize, Deserialize, TS)]
pub struct MessageAttempt {
    pub number: i32,
    pub status: String,
    pub error_code: Option<String>,
    pub error_message: Option<String>,
    #[ts(type = "string")]
    pub started_at: DateTime<Utc>,
    #[ts(type = "string | null")]
    pub finished_at: Option<DateTime<Utc>>,
}

impl MessageAttempt {
    #[must_use]
    pub fn new(attempt: &message_attempts::Model) -> Self {
        Self {
            number: attempt.number,
            status: attempt.status.clone(),
            error_code: attempt.error_code.clone(),
            error_message: attempt.error_message.clone(),
            started_at: attempt.started_at.with_timezone(&Utc),
            finished_at: attempt.finished_at.map(|at| at.with_timezone(&Utc)),
        }
    }
}

/// A message with each attempt, first first.
#[derive(Debug, Serialize, Deserialize, TS)]
pub struct MessageDetail {
    #[serde(flatten)]
    pub message: Message,
    pub attempt_log: Vec<MessageAttempt>,
}

impl MessageDetail {
    #[must_use]
    pub fn new(message: &messages::Model, attempts: &[message_attempts::Model]) -> Self {
        Self {
            message: Message::new(message),
            attempt_log: attempts.iter().map(MessageAttempt::new).collect(),
        }
    }
}
