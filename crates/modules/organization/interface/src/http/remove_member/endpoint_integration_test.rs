use contracts::http_errors::Forbidden;
use contracts::organization::{
    MembershipNotFoundError, OrganizationMembersResponse, OrganizationNotFoundError,
};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::fakes::MEMBER_CALLER_ID;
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
const UNKNOWN_ORG: Uuid = Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999);

fn target() -> Uuid {
    MEMBER_CALLER_ID.into_uuid()
}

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

async fn remove(server: &TestServer, organization: Uuid) -> Result<(), ErrorResponse> {
    server
        .client
        .endpoint("organization", "removeMember")
        .path("orgId", organization)
        .path("userId", target())
        .send_empty()
        .await
}

#[tokio::test]
async fn removes_the_target_member_from_the_org() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    seed_membership(&server, target(), ORG).await;

    remove(&server, ORG).await.unwrap();

    let after = find_members(&server, ORG).await;
    assert_eq!(
        after
            .members
            .iter()
            .any(|member| member.user_id.into_uuid() == target()),
        false
    );
}

#[tokio::test]
async fn returns_404_when_the_target_is_not_a_member_of_the_org() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let error = remove(&server, ORG).await.unwrap_err();

    assert!(error.decode::<MembershipNotFoundError>().is_some());
}

#[tokio::test]
async fn returns_404_when_the_organization_does_not_exist() {
    let server = SUITE.start().await;

    let error = remove(&server, UNKNOWN_ORG).await.unwrap_err();

    assert!(error.decode::<OrganizationNotFoundError>().is_some());
}

#[tokio::test]
async fn forbids_a_member_who_is_not_an_org_admin_from_removing_members() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    seed_membership(&server, target(), ORG).await;

    let error = remove(&server, ORG).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
