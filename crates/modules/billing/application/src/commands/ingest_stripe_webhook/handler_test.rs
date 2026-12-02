use billing_domain::ports::repositories::webhook_event_repository::WebhookEventRepository;
use billing_domain::subscription::errors::InvalidWebhookSignature;
use billing_domain::webhook_event::events::{
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeWebhookEvent,
    StripeWebhookIngested, SubscriptionEventType,
};
use billing_domain::webhook_event::specification::with_stripe_event_id;
use billing_infrastructure::clients::billing_gateway::client_fake::{
    BillingGatewayFake, FAKE_WEBHOOK_SIGNATURE,
};
use billing_infrastructure::repositories::webhook_event::repository_fake::WebhookEventRepositoryFake;
use cqrs::testing::RecordingEventBus;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;

use super::command::{IngestStripeWebhookCommand, IngestStripeWebhookError};
use super::handler::ingest_stripe_webhook_handler;

fn subscription_updated(event_id: &str) -> StripeWebhookEvent {
    StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
        event_id: event_id.to_owned(),
        kind: SubscriptionEventType::Updated,
        subscription: StripeSubscriptionSnapshot {
            stripe_subscription_id: "sub_test".to_owned(),
            status: "past_due".to_owned(),
            current_period_end: None,
        },
    })
}

struct Harness {
    gateway: BillingGatewayFake,
    webhook_events: WebhookEventRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            gateway: BillingGatewayFake::new(),
            webhook_events: WebhookEventRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn ingest(
        &self,
        event_id: &str,
        signature: &str,
    ) -> Result<(), IngestStripeWebhookError> {
        ingest_stripe_webhook_handler(
            &self.gateway,
            &self.webhook_events,
            &self.events.bus(),
            &self.unit_of_work,
            IngestStripeWebhookCommand {
                payload: serde_json::to_string(&subscription_updated(event_id)).unwrap(),
                signature: signature.to_owned(),
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn on_first_delivery_verifies_signature_claims_the_id_emits_stripe_webhook_ingested() {
    let harness = Harness::new();

    harness
        .ingest("evt_new", FAKE_WEBHOOK_SIGNATURE)
        .await
        .unwrap();

    assert!(
        harness
            .webhook_events
            .find_one(&with_stripe_event_id("evt_new"))
            .await
            .unwrap()
            .is_some()
    );
    assert_eq!(
        harness.events.of_type::<StripeWebhookIngested>(),
        vec![StripeWebhookIngested {
            stripe_event: subscription_updated("evt_new")
        }]
    );
}

#[tokio::test]
async fn on_bad_signature_fails_invalid_webhook_signature_no_claim_no_event() {
    let harness = Harness::new();

    assert_eq!(
        harness.ingest("evt_bad_sig", "wrong-signature").await,
        Err(IngestStripeWebhookError::from(InvalidWebhookSignature {
            message: "fake gateway: signature mismatch".to_owned()
        }))
    );
    assert_eq!(
        harness
            .webhook_events
            .find_one(&with_stripe_event_id("evt_bad_sig"))
            .await
            .unwrap(),
        None
    );
    assert_eq!(harness.events.of_type::<StripeWebhookIngested>(), vec![]);
}

#[tokio::test]
async fn on_redelivery_short_circuits_without_emitting_a_second_event() {
    let harness = Harness::new();

    harness
        .ingest("evt_dup", FAKE_WEBHOOK_SIGNATURE)
        .await
        .unwrap();
    harness
        .ingest("evt_dup", FAKE_WEBHOOK_SIGNATURE)
        .await
        .unwrap();

    assert_eq!(harness.events.of_type::<StripeWebhookIngested>().len(), 1);
}
