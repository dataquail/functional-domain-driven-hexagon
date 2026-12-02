use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::webhook_event::errors::{InsertWebhookEventError, WebhookEventAlreadyRecorded};
use billing_domain::webhook_event::specification::with_stripe_event_id;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;

use super::repository_live::WebhookEventRepositoryLive;

async fn repository() -> WebhookEventRepositoryLive {
    WebhookEventRepositoryLive::new(integration_database(&["billing.webhook_events"]).await)
}

#[tokio::test]
async fn inserts_an_event_id_and_decodes_it_back_via_find_one() {
    let repository = repository().await;
    repository.insert_one("evt_test_1").await.unwrap();

    let found = repository
        .find_one(&with_stripe_event_id("evt_test_1"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.stripe_event_id, "evt_test_1");
}

#[tokio::test]
async fn fails_webhook_event_already_recorded_on_a_duplicate_insert() {
    let repository = repository().await;
    repository.insert_one("evt_test_dup").await.unwrap();

    let error = repository
        .insert_one("evt_test_dup")
        .await
        .unwrap_err()
        .into_expected()
        .unwrap();
    assert_eq!(
        error,
        InsertWebhookEventError::from(WebhookEventAlreadyRecorded {
            stripe_event_id: "evt_test_dup".to_owned()
        })
    );
}

#[tokio::test]
async fn returns_null_for_an_unrecorded_event_id() {
    let repository = repository().await;

    assert_eq!(
        repository
            .find_one(&with_stripe_event_id("evt_does_not_exist"))
            .await
            .unwrap(),
        None
    );
}
