use contracts::http_errors::Forbidden;
use contracts::organization::{
    InviteUserPayload, InviteUserResponse, OrganizationNotFoundError, PendingInvitationStatus,
    PendingInvitationsResponse,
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

const UNKNOWN_ORG: Uuid = Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999);

#[tokio::test]
async fn creates_a_pending_invitation_for_the_invitee_email() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    let invited = invite(&server, "alice@example.com").await;

    let listed = find_invitations(&server).await;
    assert_eq!(listed.invitations.len(), 1);
    let invitation = listed.invitations.first().unwrap();
    assert_eq!(invitation.invitation_id, invited.invitation_id);
    assert_eq!(invitation.invitee_email, "alice@example.com");
    assert_eq!(invitation.status, PendingInvitationStatus::Pending);
}

#[tokio::test]
async fn re_inviting_the_same_email_reissues_rather_than_duplicating() {
    let server = SUITE.start().await;
    seed_org(&server).await;

    invite(&server, "alice@example.com").await;
    invite(&server, "alice@example.com").await;

    assert_eq!(find_invitations(&server).await.invitations.len(), 1);
}

#[tokio::test]
async fn returns_404_when_the_organization_does_not_exist() {
    let server = SUITE.start().await;

    let error = server
        .client
        .endpoint("organization", "inviteUser")
        .path("orgId", UNKNOWN_ORG)
        .payload(&InviteUserPayload {
            email: "alice@example.com".to_owned(),
        })
        .send::<InviteUserResponse>()
        .await
        .unwrap_err();

    assert!(error.decode::<OrganizationNotFoundError>().is_some());
}

#[tokio::test]
async fn forbids_a_member_who_is_not_an_org_admin_from_inviting() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;

    let error = server
        .client
        .endpoint("organization", "inviteUser")
        .path("orgId", ORG)
        .payload(&InviteUserPayload {
            email: "alice@example.com".to_owned(),
        })
        .send::<InviteUserResponse>()
        .await
        .unwrap_err();

    assert!(error.decode::<Forbidden>().is_some());
}
