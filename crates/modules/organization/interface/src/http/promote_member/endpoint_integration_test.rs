use contracts::http_errors::Forbidden;
use contracts::organization::{
    CreateOrganizationPayload, CreateOrganizationResponse, OrganizationMembersResponse,
    OrganizationRoleConflictError, OrganizationRoleConflictReason,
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

async fn seed_org_with_target(server: &TestServer) {
    seed_user(server, TARGET, "target@test.local").await;
    seed_org(server).await;
    seed_membership(server, TARGET, ORG).await;
}

async fn promote(server: &TestServer, organization: Uuid, user: Uuid) -> Result<(), ErrorResponse> {
    server
        .client
        .endpoint("organization", "promoteMember")
        .path("orgId", organization)
        .path("userId", user)
        .send_empty()
        .await
}

async fn is_admin(server: &TestServer, organization: Uuid) -> Option<bool> {
    find_members(server, organization)
        .await
        .members
        .iter()
        .find(|member| member.user_id.into_uuid() == TARGET)
        .map(|member| member.is_admin)
}

#[tokio::test]
async fn promotes_a_plain_member_reflected_as_is_admin_in_the_members_list() {
    let server = SUITE.start().await;
    seed_org_with_target(&server).await;

    promote(&server, ORG, TARGET).await.unwrap();

    assert_eq!(is_admin(&server, ORG).await, Some(true));
}

#[tokio::test]
async fn returns_409_organization_role_conflict_error_when_already_an_admin() {
    let server = SUITE.start().await;
    seed_org_with_target(&server).await;
    promote(&server, ORG, TARGET).await.unwrap();

    let error = promote(&server, ORG, TARGET).await.unwrap_err();

    assert_eq!(
        error
            .decode::<OrganizationRoleConflictError>()
            .map(|conflict| conflict.reason),
        Some(OrganizationRoleConflictReason::AlreadyAdmin)
    );
}

#[tokio::test]
async fn returns_403_forbidden_when_the_actor_targets_themselves() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let error = promote(&server, ORG, SUPER_ADMIN_CALLER_ID.into_uuid())
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}

#[tokio::test]
async fn lets_an_org_admin_the_creator_promote_another_member() {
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
    let organization = created.id.into_uuid();
    seed_user(&server, TARGET, "target@test.local").await;
    seed_membership(&server, TARGET, organization).await;

    promote(&server, organization, TARGET).await.unwrap();

    assert_eq!(is_admin(&server, organization).await, Some(true));
}

#[tokio::test]
async fn returns_403_forbidden_when_the_caller_is_not_an_admin_of_the_org() {
    let server = MEMBER_SUITE.start().await;
    seed_user(&server, TARGET, "target@test.local").await;
    seed_org(&server).await;

    let error = promote(&server, ORG, TARGET).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
