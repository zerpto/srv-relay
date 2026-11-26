//! This service's models.
//!
//! Every table has a single `id` primary key, a `UUIDv7`
//! generated in `ActiveModelBehavior::before_save`; the pattern is in
//! `zerpto_core::events::outbox` (`entity.rs` and `model.rs`).
