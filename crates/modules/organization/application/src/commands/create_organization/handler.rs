use cqrs::{AnyEvent, Defect, Failure, HandlerResult};
use kernel::ddd::OrganizationId;
use kernel::ports::{Clock, Crypto, DomainEventBus};
use organization_domain::membership::root_ops as membership_ops;
use organization_domain::organization::errors::SuperAdminCannotOwnOrganization;
use organization_domain::organization::root_ops as organization_ops;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
use organization_domain::organization_roles::root_ops as organization_roles_ops;
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use unit_of_work::{UnitOfWork, WithUnitOfWork};

use super::command::{CreateOrganizationCommand, CreateOrganizationError, CreatedOrganizationId};

pub struct CreateOrganizationDependencies<'a> {
    pub platform_roles: &'a dyn PlatformRoles,
    pub organizations: &'a dyn OrganizationRepository,
    pub memberships: &'a dyn MembershipRepository,
    pub organization_roles: &'a dyn OrganizationRolesRepository,
    pub event_bus: &'a DomainEventBus,
    pub unit_of_work: &'a UnitOfWork,
    pub clock: &'a dyn Clock,
    pub crypto: &'a dyn Crypto,
}

#[tracing::instrument(name = "createOrganizationHandler", skip_all)]
pub async fn create_organization_handler(
    deps: CreateOrganizationDependencies<'_>,
    command: CreateOrganizationCommand,
) -> HandlerResult<CreateOrganizationCommand> {
    async move {
        let is_super_admin = deps
            .platform_roles
            .is_super_admin(command.actor_user_id)
            .await
            .map_err(|failure| failure.map_expected(CreateOrganizationError::from))?;
        if is_super_admin {
            return Err(
                CreateOrganizationError::from(SuperAdminCannotOwnOrganization {
                    user_id: command.actor_user_id,
                })
                .into(),
            );
        }

        let now = deps.clock.now();
        let id = OrganizationId::new(deps.crypto.random_uuid_v4());
        let organization = organization_ops::create(organization_ops::CreateInput {
            id,
            name: command.name,
            now,
        });
        let membership = membership_ops::create(membership_ops::CreateInput {
            user_id: command.actor_user_id,
            organization_id: id,
            now,
        });
        let granted = organization_roles_ops::grant_role(
            &organization_roles_ops::empty(command.actor_user_id, id),
            OrganizationRoleValueObject::Admin,
            command.actor_user_id,
        )
        .map_err(|already| Failure::Defect(Defect::new(already)))?;

        deps.organizations
            .insert_one(&organization.organization)
            .await
            .map_err(|failure| failure.map_expected(CreateOrganizationError::from))?;
        deps.memberships
            .insert_one(&membership.membership)
            .await
            .map_err(|failure| failure.map_expected(CreateOrganizationError::from))?;
        deps.organization_roles
            .upsert_one(&granted.organization_roles)
            .await
            .map_err(|failure| failure.map_expected(CreateOrganizationError::from))?;

        let events = organization
            .events
            .into_iter()
            .map(AnyEvent::new)
            .chain(membership.events.into_iter().map(AnyEvent::new))
            .chain(granted.events.into_iter().map(AnyEvent::new))
            .collect();
        deps.event_bus
            .dispatch(events)
            .await
            .map_err(Failure::Defect)?;
        Ok(CreatedOrganizationId(id))
    }
    .with_unit_of_work(deps.unit_of_work)
    .await
}
