use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ddd::Spec;
use kernel::ports::{Clock, DomainEventBus};
use organization_domain::organization::errors::OrganizationNotFound;
use organization_domain::organization::root_ops::soft_delete;
use organization_domain::organization::specification::{not_deleted, with_id};
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{SoftDeleteOrganizationCommand, SoftDeleteOrganizationError};

#[tracing::instrument(name = "softDeleteOrganizationHandler", skip_all)]
pub async fn soft_delete_organization_handler(
    organizations: &dyn OrganizationRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    command: SoftDeleteOrganizationCommand,
) -> HandlerResult<SoftDeleteOrganizationCommand> {
    async move {
        let organization = organizations
            .find_one(&Spec::and([
                with_id(command.organization_id),
                not_deleted(),
            ]))
            .await
            .map_err(|failure| failure.map_expected(SoftDeleteOrganizationError::from))?
            .ok_or_else(|| {
                SoftDeleteOrganizationError::from(OrganizationNotFound {
                    organization_id: command.organization_id,
                })
            })?;
        let outcome =
            soft_delete(&organization, clock.now()).map_err(SoftDeleteOrganizationError::from)?;
        organizations
            .update_one(&outcome.organization)
            .await
            .map_err(|failure| failure.map_expected(SoftDeleteOrganizationError::from))?;
        event_bus
            .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
            .await
            .map_err(Failure::Defect)
    }
    .with_unit_of_work(unit_of_work)
    .await
}
