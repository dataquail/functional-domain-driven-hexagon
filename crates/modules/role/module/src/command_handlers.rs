use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, EventBus, SpanAttributes, handler, handlers_of};
use platform_infra::cqrs_runtime::CqrsRuntime;
use role_application::commands::grant_role::command::GrantRoleCommand;
use role_application::commands::grant_role::handler::grant_role_handler;
use role_application::commands::revoke_role::command::RevokeRoleCommand;
use role_application::commands::revoke_role::handler::revoke_role_handler;
use role_application::commands::{RoleCommandGroup, RoleCommandHandlers};
use role_domain::ports::repositories::roles_repository::RolesRepository;
use unit_of_work::UnitOfWork;

fn span_attributes() -> SpanAttributes<RoleCommandGroup> {
    SpanAttributes::new()
        .with(|command: &GrantRoleCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                ("role.name", command.role.as_str().into()),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &RevokeRoleCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                ("role.name", command.role.as_str().into()),
            ]
        })
}

/// This module's slice of the write-side dispatch surface.
pub fn role_commands(
    roles: Arc<dyn RolesRepository>,
    runtime: &CqrsRuntime,
) -> Dispatcher<RoleCommandGroup> {
    let event_bus: EventBus = runtime.event_bus().clone();
    let unit_of_work: UnitOfWork = runtime.unit_of_work().clone();
    let (grant_roles, grant_bus, grant_uow) =
        (roles.clone(), event_bus.clone(), unit_of_work.clone());
    Dispatcher::new(
        handlers_of(RoleCommandHandlers {
            grant_role: handler(move |command: GrantRoleCommand| {
                let (roles, bus, uow) = (grant_roles.clone(), grant_bus.clone(), grant_uow.clone());
                async move { grant_role_handler(&*roles, &bus, &uow, command).await }
            }),
            revoke_role: handler(move |command: RevokeRoleCommand| {
                let (roles, bus, uow) = (roles.clone(), event_bus.clone(), unit_of_work.clone());
                async move { revoke_role_handler(&*roles, &bus, &uow, command).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
