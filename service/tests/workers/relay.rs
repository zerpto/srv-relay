use loco_rs::{bgworker::BackgroundWorker, testing::prelude::*};
use serde_json::json;
use serial_test::serial;
use zerpto_core::relay::RelayMessage;
use zerpto_relay::{app::App, workers::relay::RelayWorker};

fn message(channel: &str, template: &str, data: serde_json::Value) -> RelayMessage {
    RelayMessage {
        channel: channel.to_string(),
        recipient: "ada@example.com".to_string(),
        template: template.to_string(),
        tenant_id: None,
        data,
    }
}

#[tokio::test]
#[serial]
async fn every_auth_email_is_sent() {
    let boot = boot_test::<App>().await.unwrap();
    let worker = RelayWorker::build(&boot.app_context);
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
        worker
            .perform(message("email", template, data))
            .await
            .unwrap();

        let deliveries = boot.app_context.mailer.as_ref().unwrap().deliveries();
        assert_eq!(deliveries.count, sent + 1, "{template}");
        let mail = &deliveries.messages[sent];
        assert!(mail.contains("ada@example.com"), "{template}");
        assert!(mail.contains(subject), "{template}");
    }
}

#[tokio::test]
#[serial]
async fn a_message_it_cannot_deliver_fails() {
    let boot = boot_test::<App>().await.unwrap();
    let worker = RelayWorker::build(&boot.app_context);
    let cases = [
        message("whatsapp", "auth.phone_code", json!({ "code": "123456" })),
        message("email", "auth.unknown", json!({})),
        message("email", "auth.verify_email", json!({ "name": "Ada" })),
    ];

    for case in cases {
        let template = case.template.clone();
        assert!(worker.perform(case).await.is_err(), "{template}");
    }

    let deliveries = boot.app_context.mailer.as_ref().unwrap().deliveries();
    assert_eq!(deliveries.count, 0);
}
