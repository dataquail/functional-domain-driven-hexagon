use contracts::organization::{
    InviteUserPayload, InviteUserResponse, PendingInvitationStatus, PendingInvitationsResponse,
};
use pretty_assertions::assert_eq;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const TABLES: &[&str] = &[
    "organization.invitations",
    "organization.organizations",
    "platform.roles",
    "user.users",
];

const SUITE: ServerSuite = ServerSuite::new(TABLES).seeding_callers();

const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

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

async fn invite(server: &TestServer, email: &str) -> InviteUserResponse {
    server
        .client
        .endpoint("organization", "inviteUser")
        .path("orgId", ORG)
        .payload(&InviteUserPayload {
            email: email.to_owned(),
        })
        .send()
        .await
        .unwrap()
}

async fn find_invitations(server: &TestServer) -> PendingInvitationsResponse {
    server
        .client
        .endpoint("organization", "findInvitations")
        .path("orgId", ORG)
        .send()
        .await
        .unwrap()
}

#[tokio::test]
async fn lists_open_invitations_as_pending() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    invite(&server, "alice@example.com").await;

    let listed = find_invitations(&server).await;

    assert_eq!(listed.invitations.len(), 1);
    let invitation = listed.invitations.first().unwrap();
    assert_eq!(invitation.invitee_email, "alice@example.com");
    assert_eq!(invitation.status, PendingInvitationStatus::Pending);
}

#[tokio::test]
async fn returns_an_empty_list_for_an_org_with_no_invitations() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    assert_eq!(find_invitations(&server).await.invitations.len(), 0);
}
