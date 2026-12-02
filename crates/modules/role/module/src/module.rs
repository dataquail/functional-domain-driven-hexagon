use std::sync::Arc;

use cqrs::Dispatcher;
use platform_infra::cqrs_runtime::CqrsRuntime;
use role_application::commands::RoleCommandGroup;
use role_application::queries::RoleQueryGroup;
use role_infrastructure::repositories::roles::repository_live::RolesRepositoryLive;

use crate::command_handlers::role_commands;
use crate::query_handlers::role_queries;

/// The role module's dispatch surfaces. It reaches no other module.
pub struct RoleModule {
    pub commands: Dispatcher<RoleCommandGroup>,
    pub queries: Dispatcher<RoleQueryGroup>,
}

impl RoleModule {
    pub fn new(runtime: &CqrsRuntime) -> Self {
        let roles = Arc::new(RolesRepositoryLive::new(runtime.database().clone()));
        Self {
            commands: role_commands(roles, runtime),
            queries: role_queries(runtime.database()),
        }
    }
}
