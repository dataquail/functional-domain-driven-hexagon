use cqrs::{AnyEvent, Defect, Failure, HandlerResult};
use kernel::ddd::{InvitationId, PersistenceUnavailable, Spec};
use kernel::ports::{Clock, Crypto, DomainEventBus};
use organization_domain::invitation::errors::InvitationMissingError;
use organization_domain::invitation::invitation_token_value_object::{
    InvitationTokenValueObject, TOKEN_BYTES,
};
use organization_domain::invitation::root_ops::{IssueInput, ReissueInput, issue, reissue};
use organization_domain::invitation::specification::{
    for_organization, is_open, with_invitee_email,
};
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use time::Duration;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{InviteUserCommand, InvitedInvitationId};

/// The open invitation was just read in this transaction, so failing to update it is a defect.
fn vanished(failure: Failure<InvitationMissingError>) -> Failure<PersistenceUnavailable> {
    match failure {
        Failure::Expected(InvitationMissingError::PersistenceUnavailable(down)) => down.into(),
        Failure::Expected(InvitationMissingError::InvitationNotFound(missing)) => {
            Failure::Defect(Defect::new(missing))
        }
        Failure::Defect(defect) => Failure::Defect(defect),
    }
}

#[tracing::instrument(name = "inviteUserHandler", skip_all, fields(invitation.id))]
pub async fn invite_user_handler(
    invitations: &dyn InvitationRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: InviteUserCommand,
) -> HandlerResult<InviteUserCommand> {
    async move {
        let now = clock.now();
        let token =
            InvitationTokenValueObject::from_random_bytes(&crypto.random_bytes(TOKEN_BYTES))
                .into_string();
        let expires_at = now + Duration::seconds(command.ttl_seconds);
        let open_invite = invitations
            .find_one(&Spec::and([
                for_organization(command.organization_id),
                with_invitee_email(command.invitee_email.clone()),
                is_open(),
            ]))
            .await?;

        let (id, events) = match open_invite {
            Some(open) => {
                let reissued = reissue(
                    &open,
                    ReissueInput {
                        token,
                        expires_at,
                        now,
                    },
                )
                .map_err(|not_open| Failure::Defect(Defect::new(not_open)))?;
                invitations
                    .update_one(&reissued.invitation)
                    .await
                    .map_err(vanished)?;
                (
                    open.id,
                    reissued.events.into_iter().map(AnyEvent::new).collect(),
                )
            }
            None => {
                let id = InvitationId::new(crypto.random_uuid_v4());
                let issued = issue(IssueInput {
                    id,
                    organization_id: command.organization_id,
                    invitee_email: command.invitee_email,
                    token,
                    expires_at,
                    now,
                });
                invitations.insert_one(&issued.invitation).await?;
                (id, issued.events.into_iter().map(AnyEvent::new).collect())
            }
        };
        event_bus.dispatch(events).await.map_err(Failure::Defect)?;
        tracing::Span::current().record("invitation.id", id.to_string());
        Ok(InvitedInvitationId(id))
    }
    .with_unit_of_work(unit_of_work)
    .await
}
