use std::sync::atomic::Ordering;

use loco_rs::{app::AppContext, testing::prelude::*};
use sea_orm::{EntityTrait, PaginatorTrait};
use serde_json::{json, Value};
use serial_test::serial;
use tonic::{Code, Request};
use uuid::Uuid;
use zerpto_core::events::outbox;
use zerpto_proto::relay::v1::{
    payment_gateway_service_server::PaymentGatewayService, CreatePaymentPageRequest,
    CreateRefundRequest, RefundReason,
};
use zerpto_relay::{
    app::App, grpc::payment_gateway::PaymentGateway, models::_entities::payment_pages,
};

use super::support::xendit::XenditStub;

const TOKEN: &str = "test-callback-token";

fn page_request() -> CreatePaymentPageRequest {
    CreatePaymentPageRequest {
        tenant_id: Uuid::now_v7().to_string(),
        requesting_service: "billing".to_string(),
        reference: Uuid::now_v7().to_string(),
        amount: "280000.00".to_string(),
        currency: "IDR".to_string(),
        description: "Subscription".to_string(),
        payer_email: None,
        success_url: "https://app.example.com/ok".to_string(),
        cancel_url: "https://app.example.com/cancel".to_string(),
        lifetime_seconds: 86_400,
    }
}

async fn events(ctx: &AppContext) -> u64 {
    outbox::Entity::find().count(&ctx.db).await.unwrap()
}

/// Our id of the only stored page, which Xendit knows as `external_id`.
async fn page_id(ctx: &AppContext) -> Uuid {
    payment_pages::Entity::find()
        .one(&ctx.db)
        .await
        .unwrap()
        .expect("a stored page")
        .id
}

#[tokio::test]
#[serial]
async fn a_wrong_or_missing_token_is_refused() {
    request::<App, _, _>(|request, _ctx| async move {
        let body = json!({ "external_id": Uuid::now_v7(), "status": "PAID" });
        let response = request.post("/v1/relay/xendit").json(&body).await;
        assert_eq!(response.status_code(), 401);
        let response = request
            .post("/v1/relay/xendit")
            .add_header("x-callback-token", "wrong")
            .json(&body)
            .await;
        assert_eq!(response.status_code(), 401);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn unknown_and_irrelevant_calls_change_nothing() {
    request::<App, _, _>(|request, ctx| async move {
        for body in [
            json!({ "external_id": Uuid::now_v7(), "status": "PAID" }),
            json!({ "event": "payment_method.activated", "data": {} }),
        ] {
            let response = request
                .post("/v1/relay/xendit")
                .add_header("x-callback-token", TOKEN)
                .json(&body)
                .await;
            assert_eq!(response.status_code(), 200);
        }
        let response = request
            .post("/v1/relay/xendit")
            .add_header("x-callback-token", TOKEN)
            .json(&Value::Array(Vec::new()))
            .await;
        assert_eq!(response.status_code(), 400);
        assert_eq!(events(&ctx).await, 0);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_paid_page_is_published_once() {
    request::<App, _, _>(|request, ctx| async move {
        let xendit = XenditStub::start().await;
        let gateway = PaymentGateway::new(&ctx);
        let wanted = page_request();
        let first = gateway
            .create_payment_page(Request::new(wanted.clone()))
            .await
            .unwrap()
            .into_inner();
        let again = gateway
            .create_payment_page(Request::new(wanted.clone()))
            .await
            .unwrap()
            .into_inner();
        assert_eq!(first, again);
        assert_eq!(xendit.invoices.load(Ordering::SeqCst), 1);

        let body = json!({
            "id": first.gateway_payment_id,
            "external_id": page_id(&ctx).await,
            "status": "PAID",
        });
        for _ in 0..2 {
            let response = request
                .post("/v1/relay/xendit")
                .add_header("x-callback-token", TOKEN)
                .json(&body)
                .await;
            assert_eq!(response.status_code(), 200);
        }
        assert_eq!(events(&ctx).await, 1);

        let changed = CreatePaymentPageRequest {
            amount: "1.00".to_string(),
            ..wanted
        };
        let refused = gateway
            .create_payment_page(Request::new(changed))
            .await
            .unwrap_err();
        assert_eq!(refused.code(), Code::AlreadyExists);
    })
    .await;
}

#[tokio::test]
#[serial]
async fn a_refund_is_sent_once_and_ends_by_callback() {
    request::<App, _, _>(|request, ctx| async move {
        let xendit = XenditStub::start().await;
        let gateway = PaymentGateway::new(&ctx);
        let wanted = CreateRefundRequest {
            tenant_id: Uuid::now_v7().to_string(),
            requesting_service: "billing".to_string(),
            reference: Uuid::now_v7().to_string(),
            gateway_payment_id: "6650f1c2a9b3d4e7f8012a45".to_string(),
            amount: "380000.00".to_string(),
            currency: "IDR".to_string(),
            reason: RefundReason::RequestedByCustomer.into(),
        };
        for _ in 0..2 {
            gateway
                .create_refund(Request::new(wanted.clone()))
                .await
                .unwrap();
        }
        assert_eq!(xendit.refunds.load(Ordering::SeqCst), 1);
        assert_eq!(events(&ctx).await, 0);

        let id = zerpto_relay::models::_entities::refunds::Entity::find()
            .one(&ctx.db)
            .await
            .unwrap()
            .expect("a stored refund")
            .id;
        let response = request
            .post("/v1/relay/xendit")
            .add_header("x-callback-token", TOKEN)
            .json(&json!({
                "event": "refund.succeeded",
                "data": { "id": "rfd-1", "reference_id": id, "status": "SUCCEEDED" },
            }))
            .await;
        assert_eq!(response.status_code(), 200);
        assert_eq!(events(&ctx).await, 1);
    })
    .await;
}
