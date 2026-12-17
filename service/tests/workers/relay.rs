use loco_rs::{app::AppContext, bgworker::BackgroundWorker, testing::prelude::*};
use sea_orm::{EntityTrait, PaginatorTrait};
use serde_json::json;
use serial_test::serial;
use uuid::Uuid;
use zerpto_core::{events::outbox, relay::RelayMessage};
use zerpto_relay::{
    app::App,
    models::{message_attempts, messages},
    workers::relay::RelayWorker,
};

fn message(channel: &str, template: &str, data: serde_json::Value) -> RelayMessage {
    RelayMessage {
        id: Some(Uuid::now_v7()),
        channel: channel.to_string(),
        recipient: "ada@example.com".to_string(),
        template: template.to_string(),
        data,
        ..Default::default()
    }
}

async fn logged(ctx: &AppContext, job: &RelayMessage) -> messages::Model {
    messages::Entity::find_by_id(job.id.unwrap())
        .one(&ctx.db)
        .await
        .unwrap()
        .expect("the message is logged")
}

#[tokio::test]
#[serial]
async fn every_auth_email_is_sent_and_logged() {
    let boot = boot_test::<App>().await.unwrap();
    let ctx = &boot.app_context;
    let worker = RelayWorker::build(ctx);
    let cases = [
        (
            "auth.verify_email",
            json!({ "name": "Ada", "verify_url": "http://web/verify-email?token=t" }),
            "Confirm your email address",
        ),
        (
            "auth.reset_password",
            json!({ "name": "Ada", "reset_url": "http://web/reset-password?token=t" }),
            "Reset your password",
        ),
        (
            "auth.invitation",
            json!({
                "company": "Acme",
                "accept_url": "http://web/accept-invite?token=t",
                "expires_in_days": 7,
            }),
            "You are invited to join Acme on Zerpto",
        ),
    ];

    for (sent, (template, data, subject)) in cases.into_iter().enumerate() {
        let job = message("email", template, data);
        worker.perform(job.clone()).await.unwrap();

        let deliveries = ctx.mailer.as_ref().unwrap().deliveries();
        assert_eq!(deliveries.count, sent + 1, "{template}");
        let mail = &deliveries.messages[sent];
        assert!(mail.contains("ada@example.com"), "{template}");
        assert!(mail.contains(subject), "{template}");

        let row = logged(ctx, &job).await;
        assert_eq!(row.status, "sent", "{template}");
        assert_eq!(row.attempts, 1, "{template}");
        assert!(row.sent_at.is_some(), "{template}");
        assert!(row.payload.is_none(), "the data is dropped once sent");
    }
}

#[tokio::test]
#[serial]
async fn a_message_it_cannot_deliver_fails_without_retrying() {
    let boot = boot_test::<App>().await.unwrap();
    let ctx = &boot.app_context;
    let worker = RelayWorker::build(ctx);
    let cases = [
        (
            message("whatsapp", "auth.phone_code", json!({ "code": "123456" })),
            "unsupported_channel",
        ),
        (
            message("email", "auth.unknown", json!({})),
            "unknown_template",
        ),
        (
            message("email", "auth.verify_email", json!({ "name": "Ada" })),
            "invalid_data",
        ),
    ];

    for (job, code) in cases {
        worker.perform(job.clone()).await.unwrap();
        let row = logged(ctx, &job).await;
        assert_eq!(row.status, "failed", "{code}");
        assert_eq!(row.last_error_code.as_deref(), Some(code));
        assert!(row.next_attempt_at.is_none(), "{code}");
        assert!(row.payload.is_none(), "{code}");
        let attempts = message_attempts::Model::for_message(&ctx.db, row.id)
            .await
            .unwrap();
        assert_eq!(attempts.len(), 1, "{code}");
        assert_eq!(attempts[0].error_code.as_deref(), Some(code));
        // The error never quotes the data.
        assert!(!attempts[0]
            .error_message
            .as_deref()
            .unwrap_or_default()
            .contains("123456"));
    }

    let deliveries = ctx.mailer.as_ref().unwrap().deliveries();
    assert_eq!(deliveries.count, 0);
}

#[tokio::test]
#[serial]
async fn a_job_queued_twice_is_sent_once() {
    let boot = boot_test::<App>().await.unwrap();
    let ctx = &boot.app_context;
    let worker = RelayWorker::build(ctx);
    let job = message(
        "email",
        "auth.verify_email",
        json!({ "name": "Ada", "verify_url": "http://web/verify-email?token=t" }),
    );

    worker.perform(job.clone()).await.unwrap();
    worker.perform(job.clone()).await.unwrap();

    assert_eq!(ctx.mailer.as_ref().unwrap().deliveries().count, 1);
    assert_eq!(logged(ctx, &job).await.attempts, 1);
}

#[tokio::test]
#[serial]
async fn only_messages_with_a_tenant_publish_an_event() {
    let boot = boot_test::<App>().await.unwrap();
    let ctx = &boot.app_context;
    let worker = RelayWorker::build(ctx);
    let data = json!({ "name": "Ada", "verify_url": "http://web/verify-email?token=t" });

    worker
        .perform(message("email", "auth.verify_email", data.clone()))
        .await
        .unwrap();
    assert_eq!(outbox::Entity::find().count(&ctx.db).await.unwrap(), 0);

    let tenant = Uuid::now_v7();
    // IAM sends the API id today; it is stored as the plain UUID.
    let job = RelayMessage {
        tenant_id: Some(format!("ten-{tenant}")),
        source_service: Some("iam".to_string()),
        ..message("email", "auth.verify_email", data)
    };
    worker.perform(job.clone()).await.unwrap();
    assert_eq!(logged(ctx, &job).await.tenant_id, Some(tenant));

    let events = outbox::Entity::find().all(&ctx.db).await.unwrap();
    assert_eq!(events.len(), 1);
    assert!(events[0].subject.ends_with(".message.updated"));
    let payload = &events[0].payload;
    assert_eq!(payload["tenant_id"], tenant.to_string());
    assert_eq!(payload["data"]["message_id"], job.id.unwrap().to_string());
    assert_eq!(payload["data"]["status"], "sent");
    assert!(payload["data"]["error_code"].is_null());
    assert!(
        !payload.to_string().contains("verify-email?token"),
        "no message content"
    );
}
