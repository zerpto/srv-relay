use loco_rs::testing::prelude::*;
use serial_test::serial;
use zerpto_relay::app::App;

/// An unmatched route answers with the JSON error envelope, not Loco's HTML page.
#[tokio::test]
#[serial]
async fn unknown_route_returns_json_404() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request.get("/v1/does-not-exist").await;
        assert_eq!(response.status_code(), 404);
        let body: serde_json::Value = response.json();
        assert!(body["error"]["message"].is_string());
        assert!(body["error"]["request_id"].is_string());
        assert!(body["error"].get("code").is_none());
    })
    .await;
}
