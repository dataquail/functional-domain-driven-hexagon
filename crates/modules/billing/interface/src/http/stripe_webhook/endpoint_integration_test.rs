use billing_domain::webhook_event::events::{
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, SubscriptionEventType, UnknownEventType,
};
use billing_infrastructure::clients::billing_gateway::client_fake::FAKE_WEBHOOK_SIGNATURE;
use contracts::billing::{StartSubscriptionPayload, SubscriptionResponse};
use contracts::http_errors::Unauthorized;
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::server::{ServerSuite, TestServer};

const TABLES: &[&str] = &[
    "billing.subscriptions",
    "billing.webhook_events",
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

const SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

/// An organization the caller administers, subscribed, with the Stripe id the gateway assigned.
async fn subscribed_org(server: &TestServer) -> (OrganizationId, SubscriptionResponse, String) {
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();
    let subscription: SubscriptionResponse = server
        .client
        .endpoint("billing", "startSubscription")
        .path("orgId", created.id)
        .payload(&StartSubscriptionPayload)
        .send()
        .await
        .unwrap();
    let (stripe_subscription_id,) = server
        .database
        .row::<(String,)>(
            "SELECT stripe_subscription_id FROM billing.subscriptions WHERE organization_id = $1",
            &[&created.id.into_uuid()],
        )
        .await
        .unwrap();
    (created.id, subscription, stripe_subscription_id)
}

fn updated(event_id: &str, stripe_subscription_id: &str, status: &str) -> StripeWebhookEvent {
    StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
        event_id: event_id.to_owned(),
        kind: SubscriptionEventType::Updated,
        subscription: StripeSubscriptionSnapshot {
            stripe_subscription_id: stripe_subscription_id.to_owned(),
            status: status.to_owned(),
            current_period_end: None,
        },
    })
}

async fn deliver(
    server: &TestServer,
    signature: &str,
    event: &StripeWebhookEvent,
) -> Result<(), ErrorResponse> {
    server
        .client
        .endpoint("billingWebhooks", "handleStripeWebhook")
        .header("stripe-signature", signature)
        .raw_body(serde_json::to_string(event).unwrap())
        .send_empty()
        .await
}

async fn current(server: &TestServer, org_id: OrganizationId) -> SubscriptionResponse {
    server
        .client
        .endpoint("billing", "getCurrentSubscription")
        .path("orgId", org_id)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn flips_an_existing_subscriptions_status_when_delivered_an_updated_event() {
    let server = SUITE.start().await;
    let (org_id, subscription, stripe_id) = subscribed_org(&server).await;

    deliver(
        &server,
        FAKE_WEBHOOK_SIGNATURE,
        &updated("evt_test_webhook_1", &stripe_id, "past_due"),
    )
    .await
    .unwrap();

    let after = current(&server, org_id).await;
    assert_eq!(after.status, "past_due");
    assert_eq!(after.id, subscription.id);
}

#[tokio::test]
async fn returns_401_on_a_bad_signature_without_dispatching_commands() {
    let server = SUITE.start().await;
    let (org_id, _, stripe_id) = subscribed_org(&server).await;

    let error = deliver(
        &server,
        "totally-wrong-signature",
        &updated("evt_test_bad_sig", &stripe_id, "past_due"),
    )
    .await
    .unwrap_err();

    assert_eq!(
        error.decode::<Unauthorized>(),
        Some(Unauthorized::with_message(
            "fake gateway: signature mismatch"
        ))
    );
    assert_eq!(current(&server, org_id).await.status, "active");
}

#[tokio::test]
async fn returns_401_when_the_stripe_signature_header_is_missing() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("billingWebhooks", "handleStripeWebhook")
        .raw_body("{}")
        .send_empty()
        .await
        .unwrap_err();

    assert_eq!(
        error.decode::<Unauthorized>(),
        Some(Unauthorized::with_message(
            "Missing stripe-signature header"
        ))
    );
}

#[tokio::test]
async fn is_idempotent_redelivering_the_same_event_id_does_not_fire_a_second_command_dispatch() {
    let server = SUITE.start().await;
    let (org_id, _, stripe_id) = subscribed_org(&server).await;

    deliver(
        &server,
        FAKE_WEBHOOK_SIGNATURE,
        &updated("evt_test_dedup", &stripe_id, "past_due"),
    )
    .await
    .unwrap();
    assert_eq!(current(&server, org_id).await.status, "past_due");
    deliver(
        &server,
        FAKE_WEBHOOK_SIGNATURE,
        &updated("evt_test_dedup", &stripe_id, "canceled"),
    )
    .await
    .unwrap();

    assert_eq!(current(&server, org_id).await.status, "past_due");
}

#[tokio::test]
async fn is_tolerant_of_unknown_event_types_200_no_command_dispatch() {
    let server = SUITE.start().await;
    let (org_id, _, _) = subscribed_org(&server).await;

    deliver(
        &server,
        FAKE_WEBHOOK_SIGNATURE,
        &StripeWebhookEvent::Unknown(StripeUnknownWebhookEvent {
            event_id: "evt_test_unknown".to_owned(),
            kind: UnknownEventType::Unknown,
        }),
    )
    .await
    .unwrap();

    assert_eq!(current(&server, org_id).await.status, "active");
}
