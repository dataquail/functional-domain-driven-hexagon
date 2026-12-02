use contracts::http_errors::Forbidden;
use contracts::organization::{
    CreateOrganizationPayload, CreateOrganizationResponse, OrganizationNotFoundError,
};
use pretty_assertions::assert_eq;
use test_support::server::ServerSuite;
use uuid::Uuid;

const TABLES: &[&str] = &[
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

/// Tombstoning is super-admin-only; super-admins can't create organizations, so it is seeded.
const SUITE: ServerSuite = ServerSuite::new(TABLES).seeding_callers();
const MEMBER_SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

#[tokio::test]
async fn tombstones_the_org() {
    let server = SUITE.start().await;
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&ORG],
        )
        .await
        .unwrap();

    server
        .client
        .endpoint("organization", "softDelete")
        .path("id", ORG)
        .send_empty()
        .await
        .unwrap();

    let tombstoned = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".organizations WHERE id = $1 AND deleted_at IS NOT NULL"#,
            &[&ORG],
        )
        .await
        .unwrap();
    assert_eq!(tombstoned, 1);
}

#[tokio::test]
async fn returns_404_organization_not_found_error_for_unknown_id() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("organization", "softDelete")
        .path("id", Uuid::nil())
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<OrganizationNotFoundError>().is_some());
}

#[tokio::test]
async fn returns_403_forbidden() {
    let server = MEMBER_SUITE.start().await;
    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();

    let error = server
        .client
        .endpoint("organization", "softDelete")
        .path("id", created.id)
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
