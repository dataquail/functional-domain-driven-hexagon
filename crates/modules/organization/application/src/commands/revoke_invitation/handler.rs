use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, DomainEventBus};
use organization_domain::invitation::errors::InvitationNotFound;
use organization_domain::invitation::root_ops::revoke;
use organization_domain::invitation::specification::with_id;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{RevokeInvitationCommand, RevokeInvitationError};

#[tracing::instrument(name = "revokeInvitationHandler", skip_all)]
pub async fn revoke_invitation_handler(
    invitations: &dyn InvitationRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: RevokeInvitationCommand,
) -> HandlerResult<RevokeInvitationCommand> {
    async move {
        let invitation = invitations
            .find_one(&with_id(command.invitation_id))
            .await
            .map_err(|failure| failure.map_expected(RevokeInvitationError::from))?
            .ok_or_else(|| {
                RevokeInvitationError::from(InvitationNotFound {
                    invitation_id: command.invitation_id,
                })
            })?;
        let outcome = revoke(&invitation, clock.now()).map_err(RevokeInvitationError::from)?;
        invitations
            .update_one(&outcome.invitation)
            .await
            .map_err(|failure| failure.map_expected(RevokeInvitationError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
