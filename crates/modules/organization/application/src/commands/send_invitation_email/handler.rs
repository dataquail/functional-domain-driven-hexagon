use cqrs::HandlerResult;
use organization_domain::invitation::specification::with_id;
use organization_domain::ports::clients::invitation_mailer_client::{
    InvitationMailer, SendInvitationInput,
};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;

use super::command::{SendInvitationEmailCommand, SendInvitationEmailError};

/// No unit of work: it writes nothing, and the mail transport is outside every transaction.
#[tracing::instrument(name = "sendInvitationEmailHandler", skip_all)]
pub async fn send_invitation_email_handler(
    invitations: &dyn InvitationRepository,
    mailer: &dyn InvitationMailer,
    command: SendInvitationEmailCommand,
) -> HandlerResult<SendInvitationEmailCommand> {
    let Some(invitation) = invitations
        .find_one(&with_id(command.invitation_id))
        .await
        .map_err(|failure| failure.map_expected(SendInvitationEmailError::from))?
    else {
        return Ok(());
    };
    mailer
        .send(&SendInvitationInput {
            to: invitation.invitee_email,
            token: invitation.token,
            expires_at: invitation.expires_at,
        })
        .await
        .map_err(|undelivered| SendInvitationEmailError::from(undelivered).into())
}
