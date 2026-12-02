use contracts::http_errors::Forbidden;
use contracts::organization::{
    InvitationGoneError, InvitationGoneReason, InvitationNotFoundError, InviteUserPayload,
    InviteUserResponse, PendingInvitationsResponse,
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

const MEMBER_SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();

const UNKNOWN_INVITATION: Uuid = Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222);

async fn revoke(
    server: &TestServer,
    invitation_id: impl ToString,
) -> Result<(), test_support::client::ErrorResponse> {
    server
        .client
        .endpoint("organization", "revokeInvitation")
        .path("orgId", ORG)
        .path("invitationId", invitation_id)
        .send_empty()
        .await
}

#[tokio::test]
async fn revokes_a_pending_invitation_so_it_drops_off_the_pending_list() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    let invited = invite(&server, "alice@example.com").await;

    revoke(&server, invited.invitation_id).await.unwrap();

    assert_eq!(find_invitations(&server).await.invitations.len(), 0);
}

#[tokio::test]
async fn returns_410_gone_when_the_invitation_is_already_revoked() {
    let server = SUITE.start().await;
    seed_org(&server).await;
    let invited = invite(&server, "alice@example.com").await;
    revoke(&server, invited.invitation_id).await.unwrap();

    let error = revoke(&server, invited.invitation_id).await.unwrap_err();

    assert_eq!(
        error
            .decode::<InvitationGoneError>()
            .map(|gone| gone.reason),
        Some(InvitationGoneReason::Revoked)
    );
}

#[tokio::test]
async fn returns_404_for_an_unknown_invitation() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let error = revoke(&server, UNKNOWN_INVITATION).await.unwrap_err();

    assert!(error.decode::<InvitationNotFoundError>().is_some());
}

#[tokio::test]
async fn forbids_a_member_who_is_not_an_org_admin_from_revoking() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    server
        .database
        .exec(
            r#"INSERT INTO "organization".invitations
                 (id, organization_id, invitee_email, token, expires_at, created_at)
               VALUES ($1, $2, 'alice@example.com', 'seed-token-revoke-forbidden',
                       now() + interval '7 days', now())"#,
            &[&UNKNOWN_INVITATION, &ORG],
        )
        .await
        .unwrap();

    let error = revoke(&server, UNKNOWN_INVITATION).await.unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
