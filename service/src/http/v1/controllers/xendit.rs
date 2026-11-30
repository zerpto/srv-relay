use axum::{
    body::Bytes,
    http::{HeaderMap, StatusCode},
};
use loco_rs::prelude::*;
use serde_json::Value;
use zerpto_core::http::problem::{ApiResult, Problem};

use crate::{
    models::xendit_callbacks,
    payments::report::Report,
    settings::Settings,
    workers::xendit_callback::{XenditCallbackArgs, XenditCallbackWorker},
};

/// Compares two secrets without stopping at the first difference.
fn same_secret(a: &str, b: &str) -> bool {
    a.len() == b.len()
        && a.bytes()
            .zip(b.bytes())
            .fold(0u8, |diff, (x, y)| diff | (x ^ y))
            == 0
}

/// A `503` makes Xendit send the call again.
fn not_stored(err: &impl std::fmt::Display) -> Problem {
    tracing::error!(error = %err, "could not keep a Xendit callback");
    Problem::service_unavailable("callback_not_stored", "Try again later.")
}

/// `POST /v1/relay/xendit`: Xendit reports on a payment page or a refund.
///
/// Not tenant-authenticated: `X-CALLBACK-TOKEN` must match the configured
/// token. A verified call is stored and applied in the background; one that
/// needs nothing done also gets `200`, so Xendit stops retrying.
///
/// # Errors
///
/// `401 invalid_callback_token`, `400` for a body that is not a JSON object,
/// `503` when the call cannot be stored or queued.
#[debug_handler]
pub async fn receive(
    State(ctx): State<AppContext>,
    headers: HeaderMap,
    // Read raw, so nothing is parsed before the token is checked.
    body: Bytes,
) -> ApiResult {
    let expected = Settings::load(&ctx)?.xendit.callback_token;
    let given = headers
        .get("x-callback-token")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default();
    if expected.is_empty() || !same_secret(given, &expected) {
        return Err(Problem::unauthorized(
            "invalid_callback_token",
            "The callback token is not valid.",
        ));
    }

    let body = serde_json::from_slice::<Value>(&body)
        .ok()
        .filter(Value::is_object)
        .ok_or_else(|| {
            Problem::bad_request("invalid_body", "The body must be a JSON object.")
        })?;
    if Report::parse(&body).is_none() {
        return Ok(StatusCode::OK.into_response());
    }

    let callback = xendit_callbacks::Model::store(&ctx.db, body)
        .await
        .map_err(|err| not_stored(&err))?;
    XenditCallbackWorker::perform_later(&ctx, XenditCallbackArgs { id: callback.id })
        .await
        .map_err(|err| not_stored(&err))?;
    Ok(StatusCode::OK.into_response())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tokens_are_compared_whole() {
        assert!(same_secret("abc", "abc"));
        assert!(!same_secret("abc", "abd"));
        assert!(!same_secret("abc", "abcd"));
        assert!(!same_secret("", "abc"));
    }
}
