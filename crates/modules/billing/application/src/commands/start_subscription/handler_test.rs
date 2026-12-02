use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::SubscriptionAlreadyExistsForOrganization;
use billing_domain::subscription::events::SubscriptionStarted;
use billing_domain::subscription::specification::for_organization;
use billing_infrastructure::clients::billing_gateway::client_fake::BillingGatewayFake;
use billing_infrastructure::repositories::subscription::repository_fake::SubscriptionRepositoryFake;
use cqrs::testing::RecordingEventBus;
use kernel::ddd::OrganizationId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{StartSubscriptionCommand, StartSubscriptionError, StartedSubscription};
use super::handler::start_subscription_handler;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);

struct Harness {
    subscriptions: SubscriptionRepositoryFake,
    gateway: BillingGatewayFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            subscriptions: SubscriptionRepositoryFake::new(),
            gateway: BillingGatewayFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn start(&self) -> Result<StartedSubscription, StartSubscriptionError> {
        start_subscription_handler(
            &self.subscriptions,
            &self.gateway,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(NOW),
            &self.crypto,
            StartSubscriptionCommand {
                organization_id: ACME,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn creates_stripe_customer_sub_persists_subscription_publishes_subscription_started() {
    let harness = Harness::new();

    let StartedSubscription(subscription) = harness.start().await.unwrap();

    assert_eq!(subscription.organization_id, ACME);
    assert!(subscription.stripe_customer_id.starts_with("cus_test_"));
    assert!(subscription.stripe_subscription_id.starts_with("sub_test_"));
    assert_eq!(subscription.status, "active");
    let stored = harness
        .subscriptions
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(stored.id, subscription.id);
    assert_eq!(
        harness.events.of_type::<SubscriptionStarted>(),
        vec![SubscriptionStarted {
            subscription_id: subscription.id,
            organization_id: ACME,
            stripe_subscription_id: subscription.stripe_subscription_id.clone(),
            status: "active".to_owned(),
        }]
    );
}

#[tokio::test]
async fn fails_subscription_already_exists_for_organization_on_a_second_start_for_the_same_org() {
    let harness = Harness::new();
    harness.start().await.unwrap();

    assert_eq!(
        harness.start().await,
        Err(StartSubscriptionError::from(
            SubscriptionAlreadyExistsForOrganization {
                organization_id: ACME
            }
        ))
    );
}
