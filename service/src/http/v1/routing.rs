use axum::middleware::from_fn;
use loco_rs::prelude::*;
use zerpto_core::http::problem::with_request_id;

use super::controllers::{messages, xendit};

/// Every `/v1` route group of this service.
///
/// Mounted in `App::routes` with `AppRoutes::add_routes`. A group has one
/// prefix, so each controller gets its
/// own `Routes`, with the request-id layer so errors quote it:
///
/// ```ignore
/// Routes::new()
///     .prefix("/v1/widgets")
///     .add("/", post(widgets::create))
///     .layer(from_fn(zerpto_core::http::problem::with_request_id))
/// ```
///
/// Health checks are not here: Loco's `/_health`, `/_ping` and `/_readiness`
/// are mounted by `AppRoutes::with_default_routes()`.
#[must_use]
pub fn routes() -> Vec<Routes> {
    vec![
        Routes::new()
            .prefix("/v1/relay")
            .add("/xendit", post(xendit::receive))
            .layer(from_fn(with_request_id)),
        Routes::new()
            .prefix("/v1/relay/messages")
            .add("/", get(messages::list))
            .add("/{id}", get(messages::show))
            .layer(from_fn(with_request_id)),
    ]
}
