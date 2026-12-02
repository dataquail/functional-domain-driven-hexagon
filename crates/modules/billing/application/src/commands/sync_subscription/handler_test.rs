use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::events::SubscriptionStatusChanged;
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root_ops::{CreateInput, create};
use billing_domain::subscription::specification::for_organization;
use billing_infrastructure::repositories::subscription::repository_fake::SubscriptionRepositoryFake;
use cqrs::testing::RecordingEventBus;
use kernel::ddd::OrganizationId;
use kernel::testing::FixedClock;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;

use super::command::SyncSubscriptionCommand;
use super::handler::sync_subscription_handler;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const SUBSCRIPTION: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const SEED_NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);
const STRIPE_SUBSCRIPTION: &str = "sub_test";

struct Harness {
    subscriptions: SubscriptionRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
}

impl Harness {
    fn new() -> Self {
        Self {
            subscriptions: SubscriptionRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
        }
    }

    async fn seed(&self) {
        let subscription = create(CreateInput {
            id: SUBSCRIPTION,
            organization_id: ACME,
            stripe_customer_id: "cus_seed".to_owned(),
            stripe_subscription_id: STRIPE_SUBSCRIPTION.to_owned(),
            status: "trialing".to_owned(),
            current_period_end: None,
            now: SEED_NOW,
        })
        .subscription;
        self.subscriptions.insert_one(&subscription).await.unwrap();
    }

    async fn sync(&self, stripe_subscription_id: &str) {
        sync_subscription_handler(
            &self.subscriptions,
            &self.events.bus(),
            &self.unit_of_work,
            &FixedClock::at(datetime!(2025-02-01 00:00 UTC)),
            SyncSubscriptionCommand {
                stripe_subscription_id: stripe_subscription_id.to_owned(),
                status: "active".to_owned(),
                current_period_end: None,
            },
        )
        .await
        .unwrap();
    }
}

#[tokio::test]
async fn applies_the_reported_status_and_dispatches_subscription_status_changed() {
    let harness = Harness::new();
    harness.seed().await;

    harness.sync(STRIPE_SUBSCRIPTION).await;

    let found = harness
        .subscriptions
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.status, "active");
    assert_eq!(
        harness
            .events
            .all()
            .iter()
            .map(|event| event.tag())
            .collect::<Vec<_>>(),
        vec!["SubscriptionStatusChanged"]
    );
    assert_eq!(
        harness.events.of_type::<SubscriptionStatusChanged>(),
        vec![SubscriptionStatusChanged {
            subscription_id: SUBSCRIPTION,
            organization_id: ACME,
            status: "active".to_owned(),
            previous_status: "trialing".to_owned(),
        }]
    );
}

#[tokio::test]
async fn is_a_no_op_for_an_unknown_stripe_subscription_id_out_of_order_delivery() {
    let harness = Harness::new();

    harness.sync("sub_never_seen").await;

    assert_eq!(
        harness
            .subscriptions
            .find_one(&for_organization(ACME))
            .await
            .unwrap(),
        None
    );
    assert_eq!(harness.events.all().len(), 0);
}
