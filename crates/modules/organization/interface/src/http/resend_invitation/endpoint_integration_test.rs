use contracts::organization::{
    InvitationNotFoundError, InviteUserPayload, InviteUserResponse, PendingInvitationsResponse,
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

const UNKNOWN_INVITATION: Uuid = Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222);

#[tokio::test]
async fn resends_an_open_invitation_and_keeps_it_on_the_pending_list() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    let invited = invite(&server, "alice@example.com").await;

    server
        .client
        .endpoint("organization", "resendInvitation")
        .path("orgId", ORG)
        .path("invitationId", invited.invitation_id)
        .send_empty()
        .await
        .unwrap();

    let listed = find_invitations(&server).await;
    assert_eq!(listed.invitations.len(), 1);
    assert_eq!(
        listed
            .invitations
            .first()
            .map(|invitation| invitation.invitation_id),
        Some(invited.invitation_id)
    );
}

#[tokio::test]
async fn returns_404_for_an_unknown_invitation() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let error = server
        .client
        .endpoint("organization", "resendInvitation")
        .path("orgId", ORG)
        .path("invitationId", UNKNOWN_INVITATION)
        .send_empty()
        .await
        .unwrap_err();

    assert!(error.decode::<InvitationNotFoundError>().is_some());
}
