use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::DomainEventBus;
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::errors::CannotPromoteSelf;
use role_domain::roles::root_ops;
use role_domain::roles::specification::for_user;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{GrantRoleCommand, GrantRoleError};

#[tracing::instrument(name = "grantRoleHandler", skip_all)]
pub async fn grant_role_handler(
    roles: &dyn RolesRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    command: GrantRoleCommand,
) -> HandlerResult<GrantRoleCommand> {
    async move {
        // Self-elevation is refused here whatever the policy layer decided.
        if command.actor_user_id == command.user_id {
            return Err(GrantRoleError::from(CannotPromoteSelf {
                user_id: command.user_id,
            })
            .into());
        }

        let aggregate = roles
            .find_one(&for_user(command.user_id))
            .await
            .map_err(|failure| failure.map_expected(GrantRoleError::from))?
            .unwrap_or_else(|| root_ops::empty(command.user_id));

        let outcome = root_ops::grant(&aggregate, command.role).map_err(GrantRoleError::from)?;

        roles
            .upsert_one(&outcome.roles)
            .await
            .map_err(|failure| failure.map_expected(GrantRoleError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
