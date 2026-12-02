use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root_ops::{CreateInput, create};
use billing_infrastructure::repositories::subscription::repository_live::SubscriptionRepositoryLive;
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use uuid::Uuid;

use super::handler::find_subscription_by_organization_handler;
use super::query::{FindSubscriptionByOrganizationQuery, SubscriptionView};

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const SUBSCRIPTION: SubscriptionId =
    SubscriptionId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const TABLES: &[&str] = &["billing.subscriptions", "organization.organizations"];

async fn seed_organization(database: &database::Database, id: OrganizationId, name: &str) {
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, $2, NOW(), NOW(), null)"#,
            &[&id.into_uuid(), &name],
        )
        .await
        .unwrap();
}

async fn find(
    database: &database::Database,
    organization_id: OrganizationId,
) -> Option<SubscriptionView> {
    find_subscription_by_organization_handler(
        database,
        FindSubscriptionByOrganizationQuery { organization_id },
    )
    .await
    .unwrap()
}

#[tokio::test]
async fn returns_some_view_when_a_subscription_exists_mapping_to_the_cross_boundary_shape() {
    let database = integration_database(TABLES).await;
    seed_organization(&database, ACME, "Acme").await;
    let subscription = create(CreateInput {
        id: SUBSCRIPTION,
        organization_id: ACME,
        stripe_customer_id: "cus_acme".to_owned(),
        stripe_subscription_id: "sub_acme".to_owned(),
        status: "active".to_owned(),
        current_period_end: None,
        now: datetime!(2025-01-01 00:00 UTC),
    })
    .subscription;
    SubscriptionRepositoryLive::new(database.clone())
        .insert_one(&subscription)
        .await
        .unwrap();

    assert_eq!(
        find(&database, ACME).await,
        Some(SubscriptionView {
            id: SUBSCRIPTION,
            organization_id: ACME,
            status: "active".to_owned(),
            current_period_end: None,
        })
    );
}

#[tokio::test]
async fn returns_none_when_no_subscription_exists_for_the_org() {
    let database = integration_database(TABLES).await;
    seed_organization(&database, BETA, "Beta").await;

    assert_eq!(find(&database, BETA).await, None);
}
