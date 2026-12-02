use cqrs::{AnyEvent, Defect, Failure, HandlerResult};
use kernel::ports::{Clock, DomainEventBus};
use organization_domain::domain_services::invitation_acceptance::domain_service::{
    AcceptanceEvent, accept,
};
use organization_domain::invitation::errors::{InvitationMissingError, InvitationTokenNotFound};
use organization_domain::invitation::root_ops::AcceptInput;
use organization_domain::invitation::specification::with_token;
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{AcceptInvitationCommand, AcceptInvitationError, AcceptedOrganizationId};

fn to_any_event(event: AcceptanceEvent) -> AnyEvent {
    match event {
        AcceptanceEvent::InvitationAccepted(accepted) => AnyEvent::new(accepted),
        AcceptanceEvent::MembershipCreated(created) => AnyEvent::new(created),
    }
}

/// The invitation was just read in this transaction, so failing to update it is a defect.
fn vanished(error: InvitationMissingError) -> Failure<AcceptInvitationError> {
    match error {
        InvitationMissingError::InvitationNotFound(missing) => {
            Failure::Defect(Defect::new(missing))
        }
        InvitationMissingError::PersistenceUnavailable(down) => {
            AcceptInvitationError::from(down).into()
        }
    }
}

#[tracing::instrument(
    name = "acceptInvitationHandler",
    skip_all,
    fields(invitation.id, organization.id)
)]
pub async fn accept_invitation_handler(
    platform_roles: &dyn PlatformRoles,
    invitations: &dyn InvitationRepository,
    memberships: &dyn MembershipRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: AcceptInvitationCommand,
) -> HandlerResult<AcceptInvitationCommand> {
    async move {
        let is_super_admin = platform_roles
            .is_super_admin(command.user_id)
            .await
            .map_err(|failure| failure.map_expected(AcceptInvitationError::from))?;
        if is_super_admin {
            return Err(
                AcceptInvitationError::from(SuperAdminCannotOwnOrganization {
                    user_id: command.user_id,
                })
                .into(),
            );
        }

        let invitation = invitations
            .find_one(&with_token(&command.token))
            .await
            .map_err(|failure| failure.map_expected(AcceptInvitationError::from))?
            .ok_or_else(|| AcceptInvitationError::from(InvitationTokenNotFound {}))?;
        let outcome = accept(
            &invitation,
            &AcceptInput {
                user_id: command.user_id,
                now: clock.now(),
            },
        )
        .map_err(AcceptInvitationError::from)?;

        let span = tracing::Span::current();
        span.record("invitation.id", invitation.id.to_string());
        span.record("organization.id", invitation.organization_id.to_string());
        invitations
            .update_one(&outcome.invitation)
            .await
            .map_err(|failure| match failure {
                Failure::Expected(error) => vanished(error),
                Failure::Defect(defect) => Failure::Defect(defect),
            })?;
        memberships
            .insert_one(&outcome.membership)
            .await
            .map_err(|failure| failure.map_expected(AcceptInvitationError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(to_any_event).collect())
            .await
            .map_err(Failure::Defect)?;
        Ok(AcceptedOrganizationId(invitation.organization_id))
    }
    .with_unit_of_work(unit_of_work)
    .await
}
