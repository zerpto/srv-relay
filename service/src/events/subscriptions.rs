use zerpto_core::events::consumer::Subscription;

/// The events this service consumes. Empty for now; add one entry per
/// subscription, for example:
///
/// ```ignore
/// Subscription {
///     stream: "BILLING".to_string(),
///     durable: "inventory-invoice-paid".to_string(),
///     filter_subject: "zerpto.billing.invoice.paid".to_string(),
///     handler: std::sync::Arc::new(InvoicePaidHandler),
/// }
/// ```
#[must_use]
#[allow(
    clippy::missing_const_for_fn,
    reason = "building an entry is not const"
)]
pub fn subscriptions() -> Vec<Subscription> {
    Vec::new()
}
