use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ddd::Spec;
use kernel::ports::DomainEventBus;
use organization_domain::membership::errors::MembershipNotFound;
use organization_domain::membership::root_ops::revoke;
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{LeaveOrganizationCommand, LeaveOrganizationError};

#[tracing::instrument(name = "leaveOrganizationHandler", skip_all)]
pub async fn leave_organization_handler(
    memberships: &dyn MembershipRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: LeaveOrganizationCommand,
) -> HandlerResult<LeaveOrganizationCommand> {
    async move {
        let membership = memberships
            .find_one(&Spec::and([
                for_user(command.user_id),
                for_organization(command.organization_id),
            ]))
            .await
            .map_err(|failure| failure.map_expected(LeaveOrganizationError::from))?
            .ok_or_else(|| {
                LeaveOrganizationError::from(MembershipNotFound {
                    user_id: command.user_id,
                    organization_id: command.organization_id,
                })
            })?;
        let events = revoke(&membership);
        memberships
            .delete_one(command.user_id, command.organization_id)
            .await
            .map_err(|failure| failure.map_expected(LeaveOrganizationError::from))?;
        event_bus
            .dispatch(events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
