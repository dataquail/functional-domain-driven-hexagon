use contracts::http_errors::Forbidden;
use contracts::organization::OrganizationMembersResponse;
use pretty_assertions::assert_eq;
use test_support::fakes::{MEMBER_CALLER_ID, SUPER_ADMIN_CALLER_ID};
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
const ADMIN_MEMBER: Uuid = Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa);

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

#[tokio::test]
async fn lists_members_enriched_with_email_and_the_is_admin_flag() {
    let server = SUITE.start().await;
    seed_user(&server, ADMIN_MEMBER, "admin-member@test.local").await;
    seed_org(&server).await;
    seed_membership(&server, MEMBER_CALLER_ID.into_uuid(), ORG).await;
    seed_membership(&server, ADMIN_MEMBER, ORG).await;
    seed_admin_role(&server, ADMIN_MEMBER).await;

    let listed = find_members(&server, ORG).await;

    assert_eq!(listed.members.len(), 2);
    let summary = |id: Uuid| {
        listed
            .members
            .iter()
            .find(|member| member.user_id.into_uuid() == id)
            .map(|member| (member.email.clone(), member.is_admin))
    };
    assert_eq!(
        summary(MEMBER_CALLER_ID.into_uuid()),
        Some(("member@test.local".to_owned(), false))
    );
    assert_eq!(
        summary(ADMIN_MEMBER),
        Some(("admin-member@test.local".to_owned(), true))
    );
}

#[tokio::test]
async fn lets_a_plain_member_no_admin_role_read_the_roster() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    seed_membership(&server, MEMBER_CALLER_ID.into_uuid(), ORG).await;

    let listed = find_members(&server, ORG).await;

    assert_eq!(
        listed
            .members
            .iter()
            .map(|member| (member.user_id.into_uuid(), member.is_admin))
            .collect::<Vec<_>>(),
        vec![(MEMBER_CALLER_ID.into_uuid(), false)]
    );
}

#[tokio::test]
async fn returns_403_forbidden_for_a_caller_who_is_not_a_member_of_the_org() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;

    let error = server
        .client
        .endpoint("organization", "findMembers")
        .path("orgId", ORG)
        .send::<OrganizationMembersResponse>()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
