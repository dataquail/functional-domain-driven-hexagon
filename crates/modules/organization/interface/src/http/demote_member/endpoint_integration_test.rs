use contracts::http_errors::Forbidden;
use contracts::organization::{
    OrganizationMembersResponse, OrganizationRoleConflictError, OrganizationRoleConflictReason,
};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::fakes::SUPER_ADMIN_CALLER_ID;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const TABLES: &[&str] = &[
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

const SUITE: ServerSuite = ServerSuite::new(TABLES).seeding_callers();
const MEMBER_SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);
const TARGET: Uuid = Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa);

async fn find_members(server: &TestServer, organization: Uuid) -> OrganizationMembersResponse {
    server
        .client
        .endpoint("organization", "findMembers")
        .path("orgId", organization)
        .send()
        .await
        .unwrap()
}

async fn seed_org(server: &TestServer) {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&ORG],
        )
        .await
        .unwrap();
}

async fn seed_membership(server: &TestServer, user: Uuid, organization: Uuid) {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".memberships (user_id, organization_id, created_at)
               VALUES ($1, $2, now())"#,
            &[&user, &organization],
        )
        .await
        .unwrap();
}

async fn seed_user(server: &TestServer, id: Uuid, email: &str) {
    server
        .database
        .exec(
            r#"INSERT INTO "user".users (id, email, country, street, postal_code, created_at, updated_at)
               VALUES ($1, $2, 'USA', '3 St', '00000', now(), now())
               ON CONFLICT (id) DO NOTHING"#,
            &[&id, &email],
        )
        .await
        .unwrap();
}

async fn seed_admin_role(server: &TestServer, user: Uuid) {
    server
        .database
        .exec(
            r#"INSERT INTO "organization".organization_roles (organization_id, user_id, role, issued_by, created_at)
               VALUES ($1, $2, 'admin', $3, now())"#,
            &[&ORG, &user, &SUPER_ADMIN_CALLER_ID.into_uuid()],
        )
        .await
        .unwrap();
}

async fn seed_target_member(server: &TestServer, as_admin: bool) {
    seed_user(server, TARGET, "target@test.local").await;
    seed_org(server).await;
    seed_membership(server, TARGET, ORG).await;
    if as_admin {
        seed_admin_role(server, TARGET).await;
    }
}

async fn demote(server: &TestServer) -> Result<(), ErrorResponse> {
    server
        .client
        .endpoint("organization", "demoteMember")
        .path("orgId", ORG)
        .path("userId", TARGET)
        .send_empty()
        .await
}

#[tokio::test]
async fn demotes_an_admin_reflected_as_is_admin_false_in_the_members_list() {
    let server = SUITE.start().await;
    seed_target_member(&server, true).await;

    demote(&server).await.unwrap();

    let after = find_members(&server, ORG).await;
    assert_eq!(
        after
            .members
            .iter()
            .find(|member| member.user_id.into_uuid() == TARGET)
            .map(|member| member.is_admin),
        Some(false)
    );
}

#[tokio::test]
async fn returns_409_organization_role_conflict_error_when_the_member_is_not_an_admin() {
    let server = SUITE.start().await;
    seed_target_member(&server, false).await;

    let error = demote(&server).await.unwrap_err();

    assert_eq!(
        error
            .decode::<OrganizationRoleConflictError>()
            .map(|conflict| conflict.reason),
        Some(OrganizationRoleConflictReason::NotAdmin)
    );
}

#[tokio::test]
async fn returns_403_forbidden_when_the_caller_is_not_an_admin_of_the_org() {
    let server = MEMBER_SUITE.start().await;
    seed_target_member(&server, true).await;

    let error = demote(&server).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
