#![allow(elided_lifetimes_in_paths)]
#![allow(clippy::wildcard_imports)]
pub use sea_orm_migration::prelude::*;

mod m20261130_000001_payment_gateway;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            // Core migrations first (the transactional outbox).
            Box::new(zerpto_core::events::outbox::Migration),
            Box::new(m20261130_000001_payment_gateway::Migration),
            // inject-above (do not remove this comment)
        ]
    }
}
