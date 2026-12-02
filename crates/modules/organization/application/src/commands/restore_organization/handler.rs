use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, DomainEventBus};
use organization_domain::organization::errors::OrganizationNotFound;
use organization_domain::organization::root_ops::restore;
use organization_domain::organization::specification::with_id;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{RestoreOrganizationCommand, RestoreOrganizationError};

#[tracing::instrument(name = "restoreOrganizationHandler", skip_all)]
pub async fn restore_organization_handler(
    organizations: &dyn OrganizationRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: RestoreOrganizationCommand,
) -> HandlerResult<RestoreOrganizationCommand> {
    async move {
        let organization = organizations
            .find_one(&with_id(command.organization_id))
            .await
            .map_err(|failure| failure.map_expected(RestoreOrganizationError::from))?
            .ok_or_else(|| {
                RestoreOrganizationError::from(OrganizationNotFound {
                    organization_id: command.organization_id,
                })
            })?;
        let outcome =
            restore(&organization, clock.now()).map_err(RestoreOrganizationError::from)?;
        organizations
            .update_one(&outcome.organization)
            .await
            .map_err(|failure| failure.map_expected(RestoreOrganizationError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
