use loco_rs::{bgworker::BackgroundWorker, testing::prelude::*};
use serde_json::{json, Value};
use serial_test::serial;
use uuid::Uuid;
use zerpto_core::relay::RelayMessage;
use zerpto_relay::{app::App, workers::relay::RelayWorker};

use super::support::{authorization::AuthorizationStub, token::token_for};

fn invitation(tenant: Uuid) -> RelayMessage {
    RelayMessage {
        channel: "email".to_string(),
        recipient: "budi@example.co.id".to_string(),
        template: "auth.invitation".to_string(),
        tenant_id: Some(tenant.to_string()),
        data: json!({
            "company": "Acme",
            "accept_url": "http://web/accept-invite?token=secret-token",
            "expires_in_days": 7,
        }),
        ..Default::default()
    }
}

#[tokio::test]
#[serial]
async fn a_tenant_sees_its_messages_and_their_attempts() {
    let _iam = AuthorizationStub::start().await;
    request::<App, _, _>(|request, ctx| async move {
        let tenant = Uuid::now_v7();
        let worker = RelayWorker::build(&ctx);
        let id = Uuid::now_v7();
        worker
            .perform(RelayMessage {
                id: Some(id),
                ..invitation(tenant)
            })
            .await
            .unwrap();
        // Another tenant's message is not listed.
        worker.perform(invitation(Uuid::now_v7())).await.unwrap();

        let auth = format!("Bearer {}", token_for(&ctx, tenant));
        let response = request
            .get("/v1/relay/messages")
            .add_header("authorization", auth.clone())
            .await;
        assert_eq!(response.status_code(), 200);
        let body: Value = response.json();
        let items = body["data"].as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["id"], format!("msg-{id}"));
        assert_eq!(items[0]["status"], "sent");
        assert_eq!(items[0]["attempts"], 1);
        assert_eq!(body["meta"]["pagination"]["total_items"], 1);
        // Metadata only.
        assert!(!body.to_string().contains("secret-token"));

        let response = request
            .get(&format!("/v1/relay/messages/msg-{id}"))
            .add_header("authorization", auth.clone())
            .await;
        assert_eq!(response.status_code(), 200);
        let body: Value = response.json();
        assert_eq!(body["data"]["attempt_log"][0]["number"], 1);
        assert_eq!(body["data"]["attempt_log"][0]["status"], "sent");
        assert!(!body.to_string().contains("secret-token"));

        let response = request
            .get("/v1/relay/messages?status=failed")
            .add_header("authorization", auth.clone())
            .await;
        let body: Value = response.json();
        assert_eq!(body["data"].as_array().unwrap().len(), 0);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn another_tenants_message_is_not_found() {
    let _iam = AuthorizationStub::start().await;
    request::<App, _, _>(|request, ctx| async move {
        let id = Uuid::now_v7();
        RelayWorker::build(&ctx)
            .perform(RelayMessage {
                id: Some(id),
                ..invitation(Uuid::now_v7())
            })
            .await
            .unwrap();

        let auth = format!("Bearer {}", token_for(&ctx, Uuid::now_v7()));
        let response = request
            .get(&format!("/v1/relay/messages/msg-{id}"))
            .add_header("authorization", auth)
            .await;
        assert_eq!(response.status_code(), 404);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn bad_filters_are_refused() {
    let _iam = AuthorizationStub::start().await;
    request::<App, _, _>(|request, ctx| async move {
        let auth = format!("Bearer {}", token_for(&ctx, Uuid::now_v7()));
        for query in ["status=lost", "created_after=yesterday"] {
            let response = request
                .get(&format!("/v1/relay/messages?{query}"))
                .add_header("authorization", auth.clone())
                .await;
            assert_eq!(response.status_code(), 400, "{query}");
        }
    })
    .await;
}

#[tokio::test]
#[serial]
async fn the_log_needs_a_session() {
    request::<App, _, _>(|request, _ctx| async move {
        let response = request.get("/v1/relay/messages").await;
        assert_eq!(response.status_code(), 401);
    })
    .await;
}
