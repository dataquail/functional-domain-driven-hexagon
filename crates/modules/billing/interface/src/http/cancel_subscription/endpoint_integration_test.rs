use contracts::billing::{
    StartSubscriptionPayload, SubscriptionNotFoundError, SubscriptionResponse,
};
use contracts::http_errors::Forbidden;
use contracts::ids::OrganizationId;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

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

const FOREIGN_ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

async fn create_org(server: &TestServer) -> OrganizationId {
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();
    created.id
}

/// Seeded directly: creating it through the endpoint would make the caller its admin.
async fn seed_foreign_org(server: &TestServer) -> Uuid {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&FOREIGN_ORG],
        )
        .await
        .unwrap();
    FOREIGN_ORG
}

async fn start(
    server: &TestServer,
    org_id: impl ToString,
) -> Result<SubscriptionResponse, ErrorResponse> {
    server
        .client
        .endpoint("billing", "startSubscription")
        .path("orgId", org_id)
        .payload(&StartSubscriptionPayload)
        .send()
        .await
}

async fn current(
    server: &TestServer,
    org_id: impl ToString,
) -> Result<SubscriptionResponse, ErrorResponse> {
    server
        .client
        .endpoint("billing", "getCurrentSubscription")
        .path("orgId", org_id)
        .send()
        .await
}

async fn cancel(
    server: &TestServer,
    org_id: impl ToString,
) -> Result<SubscriptionResponse, ErrorResponse> {
    server
        .client
        .endpoint("billing", "cancelSubscription")
        .path("orgId", org_id)
        .send()
        .await
}

#[tokio::test]
async fn flips_the_subscriptions_status_to_canceled_and_returns_the_canceled_view() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;
    start(&server, org_id).await.unwrap();

    let response = cancel(&server, org_id).await.unwrap();

    assert_eq!(response.organization_id, org_id);
    assert_eq!(response.status, "canceled");
    assert_eq!(current(&server, org_id).await.unwrap().status, "canceled");
}

#[tokio::test]
async fn returns_404_subscription_not_found_error_when_canceling_a_non_existent_subscription() {
    let server = SUITE.start().await;
    let org_id = create_org(&server).await;

    let error = cancel(&server, org_id).await.unwrap_err();

    assert_eq!(
        error.decode::<SubscriptionNotFoundError>(),
        Some(SubscriptionNotFoundError {
            organization_id: org_id,
            message: format!("No subscription found for organization {org_id}"),
        })
    );
}

#[tokio::test]
async fn returns_403_forbidden_for_a_caller_who_isnt_an_org_admin() {
    let server = SUITE.start().await;
    let org_id = seed_foreign_org(&server).await;

    let error = cancel(&server, org_id).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some(), "{error:?}");
}
