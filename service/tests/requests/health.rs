use loco_rs::testing::prelude::*;
use serial_test::serial;
use zerpto_relay::app::App;

/// Loco's built-in probes, mounted by `AppRoutes::with_default_routes()`.
#[tokio::test]
#[serial]
async fn probes_answer_ok() {
    request::<App, _, _>(|request, _ctx| async move {
        for path in ["/_ping", "/_health", "/_readiness"] {
            let response = request.get(path).await;
            assert_eq!(response.status_code(), 200, "{path}");
            let body: serde_json::Value = response.json();
            assert_eq!(body["ok"], true, "{path}");
        }
    })
    .await;
}
