//! This service's models.
//!
//! Every table has a single `id` primary key, a `UUIDv7`
//! generated in `ActiveModelBehavior::before_save`; the pattern is in
//! `zerpto_core::events::outbox` (`entity.rs` and `model.rs`).
// SeaORM generates `enum Relation {}` for a table with no relations.
// `unknown_lints`: older toolchains do not know `empty_enums` by this name.
#[allow(unknown_lints, clippy::empty_enums)]
pub mod _entities;
pub mod attempt;
pub mod message_attempts;
pub mod message_filter;
pub mod message_status;
pub mod messages;
pub mod payment_pages;
pub mod payment_status;
pub mod refund_status;
pub mod refunds;
pub mod xendit_callbacks;
