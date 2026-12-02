use contracts::http_errors::Forbidden;
use contracts::organization::{OrganizationNotDeletedError, OrganizationNotFoundError};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const TABLES: &[&str] = &[
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

/// Restore is super-admin-or-org-admin; super-admins can't create organizations, so they are seeded.
const SUITE: ServerSuite = ServerSuite::new(TABLES).seeding_callers();
const MEMBER_SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

async fn seed_org(server: &TestServer, deleted: bool) {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), CASE WHEN $2 THEN now() END)"#,
            &[&ORG, &deleted],
        )
        .await
        .unwrap();
}

#[tokio::test]
async fn clears_the_tombstone() {
    let server = SUITE.start().await;
    seed_org(&server, true).await;

    server
        .client
        .endpoint("organization", "restore")
        .path("id", ORG)
        .send_empty()
        .await
        .unwrap();

    let active = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".organizations WHERE id = $1 AND deleted_at IS NULL"#,
            &[&ORG],
        )
        .await
        .unwrap();
    assert_eq!(active, 1);
}

#[tokio::test]
async fn returns_409_organization_not_deleted_error_when_restoring_an_active_org() {
    let server = SUITE.start().await;
    seed_org(&server, false).await;

    let error = server
        .client
        .endpoint("organization", "restore")
        .path("id", ORG)
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<OrganizationNotDeletedError>().is_some());
}

#[tokio::test]
async fn returns_404_organization_not_found_error_for_unknown_id() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("organization", "restore")
        .path("id", Uuid::nil())
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<OrganizationNotFoundError>().is_some());
}

/// Seeded directly, so the member is not its admin: both halves of the policy must refuse.
#[tokio::test]
async fn returns_403_forbidden_for_a_caller_whos_neither_a_super_admin_nor_an_org_admin() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server, true).await;

    let error = server
        .client
        .endpoint("organization", "restore")
        .path("id", ORG)
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
