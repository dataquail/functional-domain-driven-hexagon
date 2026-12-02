use std::sync::Arc;

use authz::{BoxResolver, PolicyContribution};
use cqrs::Dispatcher;
use kernel::ports::{AppAuthz, Clock, Crypto};
use organization_module::platform::OrganizationModule;
use platform_infra::cqrs_runtime::CqrsRuntime;
use role_module::platform::RoleModule;
use todos_application::commands::TodoCommandGroup;
use todos_application::policies::policies::{TodoCollectionResource, TodoResource, todo_policies};
use todos_application::policies::resource_resolvers::{todo_collection_resolver, todo_resolver};
use todos_application::queries::TodoQueryGroup;
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;
use todos_domain::ports::acl::platform_roles_acl::PlatformRoles;
use todos_infrastructure::acl::organization_access::acl_live::OrganizationAccessLive;
use todos_infrastructure::acl::platform_roles::acl_live::PlatformRolesLive;
use todos_infrastructure::repositories::todos::repository_live::TodosRepositoryLive;

use crate::command_handlers::{TodoCommandDependencies, todo_commands};
use crate::query_handlers::todo_queries;

/// What the todos module needs beyond the modules it reaches.
pub struct TodosEnvironment {
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

/// The todos module's dispatch surfaces and its authorization contribution. Its HTTP routes are
/// `todos_routes` and `cli_todos_routes` in `platform`. It reaches organization (is the caller a
/// member?) and role (is the caller a super-admin?). Todos is a leaf: no peer reaches it.
pub struct TodosModule {
    pub commands: Dispatcher<TodoCommandGroup>,
    pub queries: Dispatcher<TodoQueryGroup>,
    platform_roles: Arc<dyn PlatformRoles>,
    organization_access: Arc<dyn OrganizationAccess>,
}

impl TodosModule {
    pub fn new(
        runtime: &CqrsRuntime,
        organization: &OrganizationModule,
        role: &RoleModule,
        environment: TodosEnvironment,
    ) -> Self {
        let database = runtime.database();
        Self {
            commands: todo_commands(TodoCommandDependencies {
                todos: Arc::new(TodosRepositoryLive::new(database.clone())),
                clock: environment.clock,
                crypto: environment.crypto,
            }),
            queries: todo_queries(database.clone()),
            platform_roles: Arc::new(PlatformRolesLive::from_role_queries(&role.queries)),
            organization_access: Arc::new(OrganizationAccessLive::from_organization_queries(
                &organization.queries,
            )),
        }
    }

    /// The checks behind the `todoCollection` and `todo` resources.
    pub fn policies(&self) -> PolicyContribution<AppAuthz> {
        todo_policies(
            Arc::clone(&self.platform_roles),
            Arc::clone(&self.organization_access),
        )
    }

    /// Echoes a `todoCollection`'s organization; nothing to load.
    pub fn collection_resolver(&self) -> BoxResolver<AppAuthz, TodoCollectionResource> {
        todo_collection_resolver()
    }

    /// Loads a `todo` scoped to its organization; a missing or cross-tenant todo is
    /// `ResourceMissing`.
    pub fn resolver(&self) -> BoxResolver<AppAuthz, TodoResource> {
        todo_resolver(self.queries.clone())
    }
}
