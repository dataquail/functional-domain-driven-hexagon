use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::{
    InsertSubscriptionError, SubscriptionAlreadyExistsForOrganization,
};
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root::SubscriptionRoot;
use billing_domain::subscription::root_ops::{CreateInput, cancel, create};
use billing_domain::subscription::specification::{for_organization, with_stripe_subscription_id};
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_fake::SubscriptionRepositoryFake;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const SUB_A: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const SUB_B: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);

fn subscription(
    id: SubscriptionId,
    organization_id: OrganizationId,
    stripe_subscription_id: &str,
) -> SubscriptionRoot {
    create(CreateInput {
        id,
        organization_id,
        stripe_customer_id: "cus_x".to_owned(),
        stripe_subscription_id: stripe_subscription_id.to_owned(),
        status: "active".to_owned(),
        current_period_end: None,
        now: NOW,
    })
    .subscription
}

#[tokio::test]
async fn stores_a_subscription_and_makes_it_findable_by_organization() {
    let repository = SubscriptionRepositoryFake::new();
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_x"))
        .await
        .unwrap();

    let found = repository
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, SUB_A);
}

#[tokio::test]
async fn fails_subscription_already_exists_for_organization_on_duplicate_org() {
    let repository = SubscriptionRepositoryFake::new();
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_x"))
        .await
        .unwrap();

    let error = repository
        .insert_one(&subscription(SUB_B, ACME, "sub_y"))
        .await
        .unwrap_err()
        .into_expected()
        .unwrap();
    assert_eq!(
        error,
        InsertSubscriptionError::from(SubscriptionAlreadyExistsForOrganization {
            organization_id: ACME
        })
    );
}

#[tokio::test]
async fn allows_different_organizations_to_each_have_their_own_subscription() {
    let repository = SubscriptionRepositoryFake::new();
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_a"))
        .await
        .unwrap();
    repository
        .insert_one(&subscription(SUB_B, BETA, "sub_b"))
        .await
        .unwrap();

    assert!(
        repository
            .find_one(&for_organization(ACME))
            .await
            .unwrap()
            .is_some()
    );
    assert!(
        repository
            .find_one(&for_organization(BETA))
            .await
            .unwrap()
            .is_some()
    );
}

#[tokio::test]
async fn replaces_an_existing_subscriptions_fields_by_id() {
    let repository = SubscriptionRepositoryFake::new();
    let active = subscription(SUB_A, ACME, "sub_x");
    repository.insert_one(&active).await.unwrap();

    repository
        .update_one(&cancel(&active, NOW).subscription)
        .await
        .unwrap();

    let found = repository
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.status, "canceled");
}

#[tokio::test]
async fn returns_the_subscription_that_has_the_matching_stripe_id() {
    let repository = SubscriptionRepositoryFake::new();
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_unique"))
        .await
        .unwrap();

    let found = repository
        .find_one(&with_stripe_subscription_id("sub_unique"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(found.id, SUB_A);
}

#[tokio::test]
async fn returns_null_when_no_subscription_has_the_given_stripe_id() {
    let repository = SubscriptionRepositoryFake::new();

    assert_eq!(
        repository
            .find_one(&with_stripe_subscription_id("sub_does_not_exist"))
            .await
            .unwrap(),
        None
    );
}

#[tokio::test]
async fn returns_null_for_an_org_with_no_subscription() {
    let repository = SubscriptionRepositoryFake::new();

    assert_eq!(
        repository.find_one(&for_organization(ACME)).await.unwrap(),
        None
    );
}
