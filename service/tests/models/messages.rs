use chrono::{Duration, Utc};
use loco_rs::{testing::prelude::*, Error};
use sea_orm::{ActiveModelTrait, IntoActiveModel};
use serde_json::json;
use serial_test::serial;
use uuid::Uuid;
use zerpto_core::relay::RelayMessage;
use zerpto_relay::{
    app::App,
    mailers::delivery_error::DeliveryError,
    models::messages::{self, MAX_ATTEMPTS},
};

const PREFIX: &str = "zerpto.relay";

fn job() -> RelayMessage {
    RelayMessage {
        id: Some(Uuid::now_v7()),
        channel: "email".to_string(),
        recipient: "ada@example.com".to_string(),
        template: "auth.verify_email".to_string(),
        data: json!({ "name": "Ada", "verify_url": "http://web/verify-email?token=t" }),
        ..Default::default()
    }
}

/// What a mail server that cannot be reached gives.
fn unreachable() -> DeliveryError {
    DeliveryError::from_send(&Error::Message("connection refused".to_string()))
}

#[tokio::test]
#[serial]
async fn a_failure_worth_retrying_is_retried_until_the_last_attempt() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    let id = messages::Model::receive(db, &job()).await.unwrap().id;

    for attempt in 1..=MAX_ATTEMPTS {
        let claimed = messages::Model::claim(db, id)
            .await
            .unwrap()
            .expect("the attempt is due");
        assert_eq!(claimed.attempt.number, attempt);
        // Not due again while it is being sent.
        assert!(messages::Model::claim(db, id).await.unwrap().is_none());

        let row = messages::Model::finish(db, PREFIX, claimed, Err(unreachable()))
            .await
            .unwrap();
        assert_eq!(row.last_error_code.as_deref(), Some("unreachable"));
        if attempt < MAX_ATTEMPTS {
            assert_eq!(row.status, "retrying");
            assert!(row.payload.is_some(), "kept for the next attempt");
            let next = row.next_attempt_at.expect("the next attempt is planned");
            assert!(next > Utc::now());
            // Not due before its time, due after it.
            assert!(messages::Model::claim(db, id).await.unwrap().is_none());
            let due = messages::Model::due(db, Utc::now() + Duration::hours(3), 100)
                .await
                .unwrap();
            assert!(due.contains(&id));
            // Bring the time forward instead of waiting.
            let mut update = row.into_active_model();
            update.next_attempt_at = sea_orm::ActiveValue::set(Some(Utc::now().into()));
            update.update(db).await.unwrap();
        } else {
            assert_eq!(row.status, "failed");
            assert!(row.next_attempt_at.is_none());
            assert!(row.payload.is_none());
        }
    }
    assert!(messages::Model::claim(db, id).await.unwrap().is_none());
}

#[tokio::test]
#[serial]
async fn a_retry_that_succeeds_is_sent() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    let id = messages::Model::receive(db, &job()).await.unwrap().id;

    let claimed = messages::Model::claim(db, id).await.unwrap().unwrap();
    let row = messages::Model::finish(db, PREFIX, claimed, Err(unreachable()))
        .await
        .unwrap();
    let mut update = row.into_active_model();
    update.next_attempt_at = sea_orm::ActiveValue::set(Some(Utc::now().into()));
    update.update(db).await.unwrap();

    let claimed = messages::Model::claim(db, id).await.unwrap().unwrap();
    let row = messages::Model::finish(db, PREFIX, claimed, Ok(()))
        .await
        .unwrap();
    assert_eq!(row.status, "sent");
    assert_eq!(row.attempts, 2);
    // The earlier failure stays visible.
    assert_eq!(row.last_error_code.as_deref(), Some("unreachable"));
    assert!(row.payload.is_none());
}

#[tokio::test]
#[serial]
async fn an_attempt_whose_run_stopped_is_taken_over() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    let id = messages::Model::receive(db, &job()).await.unwrap().id;
    // A run claims it and stops before it records anything.
    let claimed = messages::Model::claim(db, id).await.unwrap().unwrap();
    let mut update = claimed.message.into_active_model();
    update.locked_until = sea_orm::ActiveValue::set(Some(Utc::now().into()));
    update.update(db).await.unwrap();

    assert!(
        messages::Model::due(db, Utc::now() + Duration::seconds(1), 100)
            .await
            .unwrap()
            .contains(&id)
    );
    let claimed = messages::Model::claim(db, id).await.unwrap().unwrap();
    assert_eq!(claimed.attempt.number, 2);
    let attempts = zerpto_relay::models::message_attempts::Model::for_message(db, id)
        .await
        .unwrap();
    assert_eq!(
        attempts[0].status, "failed",
        "the stopped attempt is closed"
    );
}

#[tokio::test]
#[serial]
async fn old_messages_are_deleted() {
    let boot = boot_test::<App>().await.unwrap();
    let db = &boot.app_context.db;
    messages::Model::receive(db, &job()).await.unwrap();

    let deleted = messages::Model::delete_created_before(db, Utc::now() - Duration::days(90))
        .await
        .unwrap();
    assert_eq!(deleted, 0);
    let deleted = messages::Model::delete_created_before(db, Utc::now() + Duration::seconds(1))
        .await
        .unwrap();
    assert_eq!(deleted, 1);
}
