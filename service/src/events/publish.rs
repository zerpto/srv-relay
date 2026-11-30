use sea_orm::{ConnectionTrait, DbErr};
use serde_json::Value;
use uuid::Uuid;
use zerpto_core::events::{envelope::EventEnvelope, outbox};

/// Queues `zerpto.relay.<event>` in the outbox. Pass the transaction holding
/// the change the event describes. The payloads are documented in the README.
///
/// # Errors
///
/// When the insert fails.
pub async fn publish<C: ConnectionTrait>(
    db: &C,
    subject_prefix: &str,
    event: &str,
    tenant_id: Uuid,
    data: Value,
) -> Result<(), DbErr> {
    let envelope = EventEnvelope::new(event, Some(tenant_id.to_string()), data);
    outbox::Model::enqueue(db, &format!("{subject_prefix}.{event}"), &envelope).await?;
    Ok(())
}
