use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::SubscriptionNotFound;
use billing_domain::subscription::events::SubscriptionCanceled;
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root_ops::{CreateInput, create};
use billing_domain::subscription::specification::for_organization;
use billing_infrastructure::clients::billing_gateway::client_fake::BillingGatewayFake;
use billing_infrastructure::repositories::subscription::repository_fake::SubscriptionRepositoryFake;
use cqrs::testing::RecordingEventBus;
use kernel::ddd::OrganizationId;
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::{CancelSubscriptionCommand, CancelSubscriptionError, CanceledSubscription};
use super::handler::cancel_subscription_handler;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const SUBSCRIPTION: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);

struct Harness {
    subscriptions: SubscriptionRepositoryFake,
    gateway: BillingGatewayFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            subscriptions: SubscriptionRepositoryFake::new(),
            gateway: BillingGatewayFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn seed(&self) {
        let subscription = create(CreateInput {
            id: SUBSCRIPTION,
            organization_id: ACME,
            stripe_customer_id: "cus_seed".to_owned(),
            stripe_subscription_id: "sub_seed".to_owned(),
            status: "active".to_owned(),
            current_period_end: None,
            now: NOW,
        })
        .subscription;
        self.subscriptions.insert_one(&subscription).await.unwrap();
    }

    async fn cancel(&self) -> Result<CanceledSubscription, CancelSubscriptionError> {
        cancel_subscription_handler(
            &self.subscriptions,
            &self.gateway,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(NOW),
            CancelSubscriptionCommand {
                organization_id: ACME,
            },
        )
        .await
        .map_err(|failure| failure.into_expected().unwrap())
    }
}

#[tokio::test]
async fn flips_status_to_canceled_persists_publishes_subscription_canceled() {
    let harness = Harness::new();
    harness.seed().await;

    let CanceledSubscription(result) = harness.cancel().await.unwrap();

    assert_eq!(result.status, "canceled");
    let found = harness
        .subscriptions
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.status, "canceled");
    assert_eq!(
        harness.events.of_type::<SubscriptionCanceled>(),
        vec![SubscriptionCanceled {
            subscription_id: SUBSCRIPTION,
            organization_id: ACME,
        }]
    );
}

#[tokio::test]
async fn fails_subscription_not_found_when_no_subscription_exists_for_the_org() {
    let harness = Harness::new();

    assert_eq!(
        harness.cancel().await,
        Err(CancelSubscriptionError::from(SubscriptionNotFound {
            organization_id: ACME
        }))
    );
}
