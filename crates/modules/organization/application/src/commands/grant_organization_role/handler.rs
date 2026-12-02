use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ddd::Spec;
use kernel::ports::DomainEventBus;
use organization_domain::organization_roles::errors::CannotPromoteSelfInOrganization;
use organization_domain::organization_roles::root_ops::{empty, grant_role};
use organization_domain::organization_roles::specification::{for_organization, for_user};
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{GrantOrganizationRoleCommand, GrantOrganizationRoleError};

#[tracing::instrument(name = "grantOrganizationRoleHandler", skip_all)]
pub async fn grant_organization_role_handler(
    organization_roles: &dyn OrganizationRolesRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: GrantOrganizationRoleCommand,
) -> HandlerResult<GrantOrganizationRoleCommand> {
    async move {
        if command.actor_user_id == command.user_id {
            return Err(
                GrantOrganizationRoleError::from(CannotPromoteSelfInOrganization {
                    user_id: command.user_id,
                    organization_id: command.organization_id,
                })
                .into(),
            );
        }
        let aggregate = organization_roles
            .find_one(&Spec::and([
                for_user(command.user_id),
                for_organization(command.organization_id),
            ]))
            .await
            .map_err(|failure| failure.map_expected(GrantOrganizationRoleError::from))?
            .unwrap_or_else(|| empty(command.user_id, command.organization_id));
        let outcome = grant_role(&aggregate, command.role, command.actor_user_id)
            .map_err(GrantOrganizationRoleError::from)?;
        organization_roles
            .upsert_one(&outcome.organization_roles)
            .await
            .map_err(|failure| failure.map_expected(GrantOrganizationRoleError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
