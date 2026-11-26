use loco_rs::prelude::*;

/// Every `/v1` route group of this service.
///
/// Mounted in `App::routes` with `AppRoutes::add_routes`. Empty until the
/// service has endpoints. A group has one prefix, so each controller gets its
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
#[allow(
    clippy::missing_const_for_fn,
    reason = "building an entry is not const"
)]
pub fn routes() -> Vec<Routes> {
    vec![]
}
