use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, Crypto, DomainEventBus};
use organization_domain::invitation::errors::InvitationNotFound;
use organization_domain::invitation::invitation_token_value_object::{
    InvitationTokenValueObject, TOKEN_BYTES,
};
use organization_domain::invitation::root_ops::{ReissueInput, reissue};
use organization_domain::invitation::specification::with_id;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use time::Duration;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{ResendInvitationCommand, ResendInvitationError};

#[tracing::instrument(name = "resendInvitationHandler", skip_all, fields(invitation.id))]
pub async fn resend_invitation_handler(
    invitations: &dyn InvitationRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: ResendInvitationCommand,
) -> HandlerResult<ResendInvitationCommand> {
    async move {
        let now = clock.now();
        let token =
            InvitationTokenValueObject::from_random_bytes(&crypto.random_bytes(TOKEN_BYTES))
                .into_string();
        let expires_at = now + Duration::seconds(command.ttl_seconds);
        let invitation = invitations
            .find_one(&with_id(command.invitation_id))
            .await
            .map_err(|failure| failure.map_expected(ResendInvitationError::from))?
            .ok_or_else(|| {
                ResendInvitationError::from(InvitationNotFound {
                    invitation_id: command.invitation_id,
                })
            })?;
        let outcome = reissue(
            &invitation,
            ReissueInput {
                token,
                expires_at,
                now,
            },
        )
        .map_err(ResendInvitationError::from)?;
        invitations
            .update_one(&outcome.invitation)
            .await
            .map_err(|failure| failure.map_expected(ResendInvitationError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)?;
        tracing::Span::current().record("invitation.id", command.invitation_id.to_string());
        Ok(())
    }
    .with_unit_of_work(unit_of_work)
    .await
}
