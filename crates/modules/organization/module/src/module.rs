use std::sync::Arc;

use authz::{BoxResolver, PolicyContribution};
use cqrs::Dispatcher;
use kernel::ports::{AppAuthz, Clock, Crypto, Mailer};
use organization_application::commands::OrganizationCommandGroup;
use organization_application::policies::policies::{OrganizationResource, organization_policies};
use organization_application::policies::resource_resolver::organization_resolver;
use organization_application::queries::OrganizationQueryGroup;
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_infrastructure::acl::platform_roles::acl_live::PlatformRolesLive;
use organization_infrastructure::acl::users_lookup::acl_live::UsersLookupLive;
use organization_infrastructure::clients::invitation_mailer::client_live::InvitationMailerLive;
use organization_infrastructure::repositories::invitation::repository_live::InvitationRepositoryLive;
use organization_infrastructure::repositories::membership::repository_live::MembershipRepositoryLive;
use organization_infrastructure::repositories::organization::repository_live::OrganizationRepositoryLive;
use organization_infrastructure::repositories::organization_roles::repository_live::OrganizationRolesRepositoryLive;
use organization_interface::events::invitation::event_adapter::subscribe_invitation_event_adapter;
use platform_infra::cqrs_runtime::CqrsRuntime;
use role_module::platform::RoleModule;
use user_module::platform::UserModule;

use crate::command_handlers::{OrganizationCommandDependencies, organization_commands};
use crate::query_handlers::{OrganizationQueryDependencies, organization_queries};

/// What the organization module needs beyond the modules it reaches.
pub struct OrganizationEnvironment {
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
    pub mailer: Arc<dyn Mailer>,
    /// The web app's origin, where an invitation's accept link points.
    pub app_url: String,
}

/// The organization module's dispatch surfaces and its authorization contribution. Its HTTP
/// routes are `organization_routes` and `cli_organization_routes` in `platform`. It reaches role
/// (is the caller a super-admin?) and user (members' emails).
pub struct OrganizationModule {
    pub commands: Dispatcher<OrganizationCommandGroup>,
    pub queries: Dispatcher<OrganizationQueryGroup>,
    platform_roles: Arc<dyn PlatformRoles>,
}

impl OrganizationModule {
    #[expect(
        clippy::panic,
        reason = "the subscription name is a constant and the module is built once per runtime, \
                  so a duplicate is a wiring defect"
    )]
    pub fn new(
        runtime: &CqrsRuntime,
        role: &RoleModule,
        user: &UserModule,
        environment: OrganizationEnvironment,
    ) -> Self {
        let database = runtime.database();
        let platform_roles: Arc<dyn PlatformRoles> =
            Arc::new(PlatformRolesLive::from_role_queries(&role.queries));
        let commands = organization_commands(OrganizationCommandDependencies {
            platform_roles: Arc::clone(&platform_roles),
            organizations: Arc::new(OrganizationRepositoryLive::new(database.clone())),
            memberships: Arc::new(MembershipRepositoryLive::new(database.clone())),
            invitations: Arc::new(InvitationRepositoryLive::new(database.clone())),
            organization_roles: Arc::new(OrganizationRolesRepositoryLive::new(database.clone())),
            invitation_mailer: Arc::new(InvitationMailerLive::new(
                environment.mailer,
                environment.app_url,
            )),
            event_bus: runtime.event_bus().clone(),
            unit_of_work: runtime.unit_of_work().clone(),
            clock: Arc::clone(&environment.clock),
            crypto: environment.crypto,
        });
        let queries = organization_queries(OrganizationQueryDependencies {
            database: database.clone(),
            users_lookup: Arc::new(UsersLookupLive::from_user_queries(&user.queries)),
            clock: environment.clock,
        });
        if let Err(duplicate) = subscribe_invitation_event_adapter(runtime.event_bus(), &commands) {
            panic!("the organization module was subscribed twice: {duplicate}");
        }
        Self {
            commands,
            queries,
            platform_roles,
        }
    }

    /// The checks behind the `organization` and `organizationCollection` resources.
    pub fn policies(&self) -> PolicyContribution<AppAuthz> {
        organization_policies(Arc::clone(&self.platform_roles), self.queries.clone())
    }

    /// Loads an `organization` resource for a scoped check; an unknown id is `ResourceMissing`.
    pub fn resolver(&self) -> BoxResolver<AppAuthz, OrganizationResource> {
        organization_resolver(self.queries.clone())
    }
}
