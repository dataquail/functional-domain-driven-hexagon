use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ddd::Spec;
use kernel::ports::DomainEventBus;
use organization_domain::organization_roles::root_ops::{empty, revoke_role};
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{RevokeOrganizationRoleCommand, RevokeOrganizationRoleError};

#[tracing::instrument(name = "revokeOrganizationRoleHandler", skip_all)]
pub async fn revoke_organization_role_handler(
    organization_roles: &dyn OrganizationRolesRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: RevokeOrganizationRoleCommand,
) -> HandlerResult<RevokeOrganizationRoleCommand> {
    async move {
        let aggregate = organization_roles
            .find_one(&Spec::and([
                for_user(command.user_id),
                for_organization(command.organization_id),
            ]))
            .await
            .map_err(|failure| failure.map_expected(RevokeOrganizationRoleError::from))?
            .unwrap_or_else(|| empty(command.user_id, command.organization_id));
        let outcome =
            revoke_role(&aggregate, command.role).map_err(RevokeOrganizationRoleError::from)?;
        organization_roles
            .upsert_one(&outcome.organization_roles)
            .await
            .map_err(|failure| failure.map_expected(RevokeOrganizationRoleError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
