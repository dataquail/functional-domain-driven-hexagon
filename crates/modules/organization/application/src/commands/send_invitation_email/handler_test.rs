use kernel::ddd::{InvitationId, OrganizationId};
use organization_domain::invitation::root::InvitationRoot;
use organization_domain::invitation::root_ops::{IssueInput, issue};
use organization_domain::ports::clients::invitation_mailer_client::SendInvitationInput;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_infrastructure::clients::invitation_mailer::client_fake::InvitationMailerFake;
use organization_infrastructure::repositories::invitation::repository_fake::InvitationRepositoryFake;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::command::SendInvitationEmailCommand;
use super::handler::send_invitation_email_handler;

const INVITATION: InvitationId =
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const EXPIRES_AT: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: INVITATION,
        organization_id: ORG,
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-stored".to_owned(),
        expires_at: EXPIRES_AT,
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .invitation
}

async fn send(invitations: &InvitationRepositoryFake, mailer: &InvitationMailerFake) {
    send_invitation_email_handler(
        invitations,
        mailer,
        SendInvitationEmailCommand {
            invitation_id: INVITATION,
        },
    )
    .await
    .unwrap();
}

#[tokio::test]
async fn sends_the_stored_token_and_expiry_to_the_invitee() {
    let (invitations, mailer) = (InvitationRepositoryFake::new(), InvitationMailerFake::new());
    invitations.insert_one(&seed()).await.unwrap();

    send(&invitations, &mailer).await;

    assert_eq!(
        mailer.sent(),
        vec![SendInvitationInput {
            to: "alice@example.com".to_owned(),
            token: "tok-stored".to_owned(),
            expires_at: EXPIRES_AT,
        }]
    );
}

#[tokio::test]
async fn sends_nothing_when_the_invitation_is_gone() {
    let (invitations, mailer) = (InvitationRepositoryFake::new(), InvitationMailerFake::new());

    send(&invitations, &mailer).await;

    assert_eq!(mailer.sent(), vec![]);
}
