use contracts::organization::{MembershipNotFoundError, OrganizationMembersResponse};
use pretty_assertions::assert_eq;
use test_support::fakes::SUPER_ADMIN_CALLER_ID;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const SUITE: ServerSuite = ServerSuite::new(&[
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.seeding_callers();

const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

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

async fn leave(server: &TestServer) -> Result<(), test_support::client::ErrorResponse> {
    server
        .client
        .endpoint("organization", "leave")
        .path("orgId", ORG)
        .send_empty()
        .await
}

#[tokio::test]
async fn removes_the_callers_membership() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    seed_membership(&server, SUPER_ADMIN_CALLER_ID.into_uuid(), ORG).await;

    leave(&server).await.unwrap();

    let after = find_members(&server, ORG).await;
    assert_eq!(
        after
            .members
            .iter()
            .any(|member| member.user_id.into_uuid() == SUPER_ADMIN_CALLER_ID.into_uuid()),
        false
    );
}

#[tokio::test]
async fn returns_404_when_the_caller_is_not_a_member() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let error = leave(&server).await.unwrap_err();

    assert!(error.decode::<MembershipNotFoundError>().is_some());
}
