use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ddd::Spec;
use kernel::ports::DomainEventBus;
use organization_domain::membership::errors::MembershipNotFound;
use organization_domain::membership::root_ops::revoke;
use organization_domain::membership::specification::{for_organization, for_user};
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{RemoveMemberCommand, RemoveMemberError};

#[tracing::instrument(name = "removeMemberHandler", skip_all)]
pub async fn remove_member_handler(
    memberships: &dyn MembershipRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: RemoveMemberCommand,
) -> HandlerResult<RemoveMemberCommand> {
    async move {
        let membership = memberships
            .find_one(&Spec::and([
                for_user(command.target_user_id),
                for_organization(command.organization_id),
            ]))
            .await
            .map_err(|failure| failure.map_expected(RemoveMemberError::from))?
            .ok_or_else(|| {
                RemoveMemberError::from(MembershipNotFound {
                    user_id: command.target_user_id,
                    organization_id: command.organization_id,
                })
            })?;
        let events = revoke(&membership);
        memberships
            .delete_one(command.target_user_id, command.organization_id)
            .await
            .map_err(|failure| failure.map_expected(RemoveMemberError::from))?;
        event_bus
            .dispatch(events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
