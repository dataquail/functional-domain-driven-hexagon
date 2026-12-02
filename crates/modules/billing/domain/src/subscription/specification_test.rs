use kernel::ddd::{Criteria, OrganizationId, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::id::SubscriptionId;
use super::root::SubscriptionRoot;
use super::root_ops::{CreateInput, create};
use super::specification::{for_organization, with_stripe_subscription_id};

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

fn acme_subscription() -> SubscriptionRoot {
    create(CreateInput {
        id: SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa)),
        organization_id: ACME,
        stripe_customer_id: "cus_x".to_owned(),
        stripe_subscription_id: "sub_x".to_owned(),
        status: "active".to_owned(),
        current_period_end: None,
        now: datetime!(2025-01-01 00:00 UTC),
    })
    .subscription
}

#[test]
fn matches_the_subscription_for_the_given_organization_and_no_other() {
    assert!(for_organization(ACME).is_satisfied_by(&acme_subscription()));
    assert!(!for_organization(BETA).is_satisfied_by(&acme_subscription()));
}

#[test]
fn carries_an_eq_criteria_over_the_organization_id_column() {
    assert_eq!(
        for_organization(ACME).criteria(),
        &Criteria::Eq {
            field: "organizationId",
            value: Scalar::Uuid(ACME.into_uuid())
        }
    );
}

#[test]
fn matches_the_subscription_with_the_given_stripe_subscription_id_and_no_other() {
    assert!(with_stripe_subscription_id("sub_x").is_satisfied_by(&acme_subscription()));
    assert!(!with_stripe_subscription_id("sub_y").is_satisfied_by(&acme_subscription()));
}

#[test]
fn carries_an_eq_criteria_over_the_stripe_subscription_id_column() {
    assert_eq!(
        with_stripe_subscription_id("sub_x").criteria(),
        &Criteria::Eq {
            field: "stripeSubscriptionId",
            value: Scalar::Text("sub_x".to_owned())
        }
    );
}
