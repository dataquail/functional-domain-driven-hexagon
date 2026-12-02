use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::webhook_event::errors::{InsertWebhookEventError, WebhookEventAlreadyRecorded};
use billing_domain::webhook_event::specification::with_stripe_event_id;
use pretty_assertions::assert_eq;

use super::repository_fake::WebhookEventRepositoryFake;

#[tokio::test]
async fn persists_the_event_id_and_makes_it_findable() {
    let repository = WebhookEventRepositoryFake::new();
    repository.insert_one("evt_abc").await.unwrap();

    let found = repository
        .find_one(&with_stripe_event_id("evt_abc"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.stripe_event_id, "evt_abc");
}

#[tokio::test]
async fn fails_webhook_event_already_recorded_on_a_duplicate_insert() {
    let repository = WebhookEventRepositoryFake::new();
    repository.insert_one("evt_abc").await.unwrap();

    let error = repository
        .insert_one("evt_abc")
        .await
        .unwrap_err()
        .into_expected()
        .unwrap();
    assert_eq!(
        error,
        InsertWebhookEventError::from(WebhookEventAlreadyRecorded {
            stripe_event_id: "evt_abc".to_owned()
        })
    );
}

#[tokio::test]
async fn treats_distinct_event_ids_independently() {
    let repository = WebhookEventRepositoryFake::new();
    repository.insert_one("evt_a").await.unwrap();
    repository.insert_one("evt_b").await.unwrap();

    assert!(
        repository
            .find_one(&with_stripe_event_id("evt_a"))
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        repository
            .find_one(&with_stripe_event_id("evt_b"))
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn returns_null_when_no_event_has_been_recorded_for_the_id() {
    let repository = WebhookEventRepositoryFake::new();

    assert_eq!(
        repository
            .find_one(&with_stripe_event_id("evt_unknown"))
            .await
            .unwrap(),
        None
    );
}
