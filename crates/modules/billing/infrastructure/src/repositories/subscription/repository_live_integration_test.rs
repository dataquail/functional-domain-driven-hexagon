use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::{
    InsertSubscriptionError, SubscriptionAlreadyExistsForOrganization,
};
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root::SubscriptionRoot;
use billing_domain::subscription::root_ops::{CreateInput, cancel, create};
use billing_domain::subscription::specification::{for_organization, with_stripe_subscription_id};
use database::Database;
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::repository_live::SubscriptionRepositoryLive;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const SUB_A: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const SUB_B: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));
const NOW: OffsetDateTime = datetime!(2025-01-01 00:00 UTC);
const PERIOD_END: OffsetDateTime = datetime!(2025-02-01 00:00 UTC);

fn subscription(
    id: SubscriptionId,
    organization_id: OrganizationId,
    stripe_subscription_id: &str,
) -> SubscriptionRoot {
    create(CreateInput {
        id,
        organization_id,
        stripe_customer_id: format!("cus_{organization_id}"),
        stripe_subscription_id: stripe_subscription_id.to_owned(),
        status: "active".to_owned(),
        current_period_end: Some(PERIOD_END),
        now: NOW,
    })
    .subscription
}

async fn seed_organization(database: &Database, id: OrganizationId, name: &str) {
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, $2, NOW(), NOW(), null)"#,
            &[&id.into_uuid(), &name],
        )
        .await
        .unwrap();
}

async fn setup() -> (Database, SubscriptionRepositoryLive) {
    let database =
        integration_database(&["billing.subscriptions", "organization.organizations"]).await;
    let repository = SubscriptionRepositoryLive::new(database.clone());
    (database, repository)
}

#[tokio::test]
async fn persists_and_decodes_back_via_find_one_for_organization() {
    let (database, repository) = setup().await;
    seed_organization(&database, ACME, "Acme").await;
    let acme = subscription(SUB_A, ACME, "sub_acme");
    repository.insert_one(&acme).await.unwrap();

    let found = repository.find_one(&for_organization(ACME)).await.unwrap();
    assert_eq!(found, Some(acme));
}

#[tokio::test]
async fn fails_subscription_already_exists_for_organization_on_duplicate_org() {
    let (database, repository) = setup().await;
    seed_organization(&database, ACME, "Acme").await;
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_a"))
        .await
        .unwrap();

    let error = repository
        .insert_one(&subscription(SUB_B, ACME, "sub_b"))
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
async fn replaces_status_current_period_end_updated_at_for_the_matching_id() {
    let (database, repository) = setup().await;
    seed_organization(&database, ACME, "Acme").await;
    let active = subscription(SUB_A, ACME, "sub_acme");
    repository.insert_one(&active).await.unwrap();
    let canceled = cancel(&active, datetime!(2025-01-15 00:00 UTC)).subscription;

    repository.update_one(&canceled).await.unwrap();

    let found = repository.find_one(&for_organization(ACME)).await.unwrap();
    assert_eq!(found, Some(canceled));
}

#[tokio::test]
async fn returns_the_subscription_that_has_the_matching_stripe_id_cross_tenant_safe() {
    let (database, repository) = setup().await;
    seed_organization(&database, ACME, "Acme").await;
    seed_organization(&database, BETA, "Beta").await;
    repository
        .insert_one(&subscription(SUB_A, ACME, "sub_acme_id"))
        .await
        .unwrap();
    repository
        .insert_one(&subscription(SUB_B, BETA, "sub_beta_id"))
        .await
        .unwrap();

    let found = repository
        .find_one(&with_stripe_subscription_id("sub_beta_id"))
        .await
        .unwrap()
        .unwrap();
    assert_eq!((found.id, found.organization_id), (SUB_B, BETA));
}

#[tokio::test]
async fn returns_null_when_no_subscription_matches() {
    let (_database, repository) = setup().await;

    assert_eq!(
        repository
            .find_one(&with_stripe_subscription_id("sub_unknown"))
            .await
            .unwrap(),
        None
    );
}
