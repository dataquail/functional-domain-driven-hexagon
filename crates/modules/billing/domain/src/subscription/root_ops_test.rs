use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::events::{SubscriptionCanceled, SubscriptionStarted, SubscriptionStatusChanged};
use super::id::SubscriptionId;
use super::root::SubscriptionRoot;
use super::root_ops::{ApplyStatusInput, CreateInput, apply_status, cancel, create};

const SUBSCRIPTION: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 00:00 UTC);
const PERIOD_END: OffsetDateTime = datetime!(2025-02-15 00:00 UTC);

fn input(
    stripe_customer_id: &str,
    stripe_subscription_id: &str,
    status: &str,
    current_period_end: Option<OffsetDateTime>,
) -> CreateInput {
    CreateInput {
        id: SUBSCRIPTION,
        organization_id: ORGANIZATION,
        stripe_customer_id: stripe_customer_id.to_owned(),
        stripe_subscription_id: stripe_subscription_id.to_owned(),
        status: status.to_owned(),
        current_period_end,
        now: NOW,
    }
}

fn fresh(status: &str) -> SubscriptionRoot {
    create(input("cus_test", "sub_test", status, Some(PERIOD_END))).subscription
}

#[test]
fn constructs_a_subscription_carrying_the_given_ids_status_period() {
    let subscription =
        create(input("cus_abc", "sub_xyz", "trialing", Some(PERIOD_END))).subscription;

    assert_eq!(
        subscription,
        SubscriptionRoot {
            id: SUBSCRIPTION,
            organization_id: ORGANIZATION,
            stripe_customer_id: "cus_abc".to_owned(),
            stripe_subscription_id: "sub_xyz".to_owned(),
            status: "trialing".to_owned(),
            current_period_end: Some(PERIOD_END),
            created_at: NOW,
            updated_at: NOW,
        }
    );
}

#[test]
fn emits_exactly_one_subscription_started_event_with_the_gateway_ids_and_status() {
    let events = create(input("cus_abc", "sub_xyz", "active", None)).events;

    assert_eq!(
        events,
        vec![SubscriptionStarted {
            subscription_id: SUBSCRIPTION,
            organization_id: ORGANIZATION,
            stripe_subscription_id: "sub_xyz".to_owned(),
            status: "active".to_owned(),
        }]
    );
}

#[test]
fn accepts_an_absent_current_period_end() {
    let subscription = create(input("cus_abc", "sub_xyz", "incomplete", None)).subscription;

    assert_eq!(subscription.current_period_end, None);
}

#[test]
fn replaces_status_current_period_end_updated_at_and_preserves_identity_columns() {
    let subscription = fresh("trialing");
    let new_period_end = datetime!(2025-03-01 00:00 UTC);

    let outcome = apply_status(
        &subscription,
        ApplyStatusInput {
            status: "active".to_owned(),
            current_period_end: Some(new_period_end),
            now: LATER,
        },
    );

    assert_eq!(
        outcome.subscription,
        SubscriptionRoot {
            status: "active".to_owned(),
            current_period_end: Some(new_period_end),
            updated_at: LATER,
            ..subscription
        }
    );
    assert_eq!(
        outcome.events,
        vec![SubscriptionStatusChanged {
            subscription_id: SUBSCRIPTION,
            organization_id: ORGANIZATION,
            status: "active".to_owned(),
            previous_status: "trialing".to_owned(),
        }]
    );
}

#[test]
fn is_idempotent_re_applying_the_same_status_still_returns_post_state_with_previous_status_equal() {
    let subscription = fresh("active");

    let outcome = apply_status(
        &subscription,
        ApplyStatusInput {
            status: "active".to_owned(),
            current_period_end: subscription.current_period_end,
            now: LATER,
        },
    );

    assert_eq!(outcome.subscription.status, "active");
    assert_eq!(
        outcome
            .events
            .iter()
            .map(|event| event.previous_status.as_str())
            .collect::<Vec<_>>(),
        vec!["active"]
    );
}

#[test]
fn sets_status_to_canceled_preserves_current_period_end_refreshes_updated_at() {
    let subscription = fresh("active");

    let outcome = cancel(&subscription, LATER);

    assert_eq!(outcome.subscription.status, "canceled");
    assert_eq!(
        outcome.subscription.current_period_end,
        subscription.current_period_end
    );
    assert_eq!(outcome.subscription.updated_at, LATER);
    assert_eq!(
        outcome.events,
        vec![SubscriptionCanceled {
            subscription_id: subscription.id,
            organization_id: subscription.organization_id,
        }]
    );
}

#[test]
fn apply_status_cancel_do_not_mutate_the_input_subscription() {
    let subscription = fresh("active");
    let before = subscription.clone();

    apply_status(
        &subscription,
        ApplyStatusInput {
            status: "past_due".to_owned(),
            current_period_end: None,
            now: LATER,
        },
    );
    cancel(&subscription, LATER);

    assert_eq!(subscription, before);
}
