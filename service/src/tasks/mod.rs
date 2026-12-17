//! Loco tasks (`cargo loco task <name>`), registered in `App::register_tasks`.
//!
//! A task can also run on a schedule: see `scheduler:` in `config/*.yaml`.
//! `outbox:cleanup` comes from `zerpto_core::events::cleanup`.

pub mod xendit_callbacks;

pub mod relay_retry;

pub mod messages_cleanup;
