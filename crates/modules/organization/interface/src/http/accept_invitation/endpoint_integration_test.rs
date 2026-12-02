use contracts::invitations::AcceptInvitationResponse;
use contracts::organization::{
    InvitationGoneError, InvitationGoneReason, InvitationNotFoundError,
    SuperAdminCannotOwnOrganizationError,
};
use pretty_assertions::assert_eq;
use test_support::client::ErrorResponse;
use test_support::fakes::MEMBER_CALLER_ID;
use test_support::server::{ServerSuite, TestServer};
use uuid::Uuid;

const TABLES: &[&str] = &[
    "organization.invitations",
    "organization.memberships",
    "organization.organizations",
    "user.users",
];

/// Accepting provisions a membership for the caller, and a super-admin can't own an organization.
const MEMBER_SUITE: ServerSuite = ServerSuite::new(TABLES).as_member().seeding_callers();
const SUPER_ADMIN_SUITE: ServerSuite = ServerSuite::new(TABLES).seeding_callers();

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

/// The invite endpoint never returns the token (it is the e-mailed credential), so the
/// invitation is seeded with a known one.
async fn seed_invitation(server: &TestServer, token: &str, state: &str) {
    let (expires_at, revoked_at) = match state {
        "revoked" => ("now() + interval '7 days'", "'2020-01-01T00:00:00Z'"),
        "expired" => ("now() - interval '7 days'", "null"),
        _ => ("now() + interval '7 days'", "null"),
    };
    server
        .database
        .exec(
            &format!(
                r#"INSERT INTO "organization".invitations
                     (organization_id, invitee_email, token, expires_at, accepted_at, revoked_at, created_at)
                   VALUES ($1, 'alice@example.com', $2, {expires_at}, null, {revoked_at}, now())"#
            ),
            &[&ORG, &token],
        )
        .await
        .unwrap();
}

async fn accept(
    server: &TestServer,
    token: &str,
) -> Result<AcceptInvitationResponse, ErrorResponse> {
    server
        .client
        .endpoint("invitations", "accept")
        .path("token", token)
        .send()
        .await
}

#[tokio::test]
async fn accepts_a_pending_invitation_and_provisions_membership() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    seed_invitation(&server, "accept-token-happy-path", "pending").await;

    let accepted = accept(&server, "accept-token-happy-path").await.unwrap();

    assert_eq!(accepted.organization_id.into_uuid(), ORG);
    let memberships = server
        .database
        .exec(
            r#"SELECT 1 FROM "organization".memberships WHERE user_id = $1 AND organization_id = $2"#,
            &[&MEMBER_CALLER_ID.into_uuid(), &ORG],
        )
        .await
        .unwrap();
    assert_eq!(memberships, 1);
}

#[tokio::test]
async fn returns_404_for_an_unknown_token() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;

    let error = accept(&server, "nope").await.unwrap_err();

    assert!(error.decode::<InvitationNotFoundError>().is_some());
}

#[tokio::test]
async fn returns_410_gone_for_an_already_revoked_invitation() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    seed_invitation(&server, "accept-token-revoked", "revoked").await;

    let error = accept(&server, "accept-token-revoked").await.unwrap_err();

    assert_eq!(
        error
            .decode::<InvitationGoneError>()
            .map(|gone| gone.reason),
        Some(InvitationGoneReason::Revoked)
    );
}

#[tokio::test]
async fn returns_410_gone_for_an_expired_invitation() {
    let server = MEMBER_SUITE.start().await;
    seed_org(&server).await;
    seed_invitation(&server, "accept-token-expired", "expired").await;

    let error = accept(&server, "accept-token-expired").await.unwrap_err();

    assert_eq!(
        error
            .decode::<InvitationGoneError>()
            .map(|gone| gone.reason),
        Some(InvitationGoneReason::Expired)
    );
}

#[tokio::test]
async fn refuses_a_super_admin_caller_with_409() {
    let server = SUPER_ADMIN_SUITE.start().await;
    seed_org(&server).await;
    seed_invitation(&server, "accept-token-superadmin", "pending").await;

    let error = accept(&server, "accept-token-superadmin")
        .await
        .unwrap_err();

    assert!(
        error
            .decode::<SuperAdminCannotOwnOrganizationError>()
            .is_some()
    );
}
