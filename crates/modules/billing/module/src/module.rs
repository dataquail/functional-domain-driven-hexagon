use std::sync::Arc;

use authz::{BoxResolver, PolicyContribution};
use billing_application::commands::BillingCommandGroup;
use billing_application::policies::policies::{BillingResource, billing_policies};
use billing_application::policies::resource_resolver::billing_resolver;
use billing_application::queries::BillingQueryGroup;
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use billing_domain::ports::acl::platform_roles_acl::PlatformRoles;
use billing_domain::ports::clients::billing_gateway_client::BillingGateway;
use billing_infrastructure::acl::organization_access::acl_live::OrganizationAccessLive;
use billing_infrastructure::acl::platform_roles::acl_live::PlatformRolesLive;
use billing_infrastructure::repositories::subscription::repository_live::SubscriptionRepositoryLive;
use billing_infrastructure::repositories::webhook_event::repository_live::WebhookEventRepositoryLive;
use billing_interface::events::stripe_webhook::event_adapter::subscribe_stripe_webhook_event_adapter;
use cqrs::Dispatcher;
use kernel::ports::{AppAuthz, Clock, Crypto};
use organization_module::platform::OrganizationModule;
use platform_infra::cqrs_runtime::CqrsRuntime;
use role_module::platform::RoleModule;

use crate::command_handlers::{BillingCommandDependencies, billing_commands};
use crate::query_handlers::{BillingQueryDependencies, billing_queries};

/// What the billing module needs beyond the modules it reaches. The gateway differs between
/// composition roots — Stripe in production, the fake under test — so the root supplies it.
pub struct BillingEnvironment {
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
    pub gateway: Arc<dyn BillingGateway>,
}

/// The billing module's dispatch surfaces and its authorization contribution. Its HTTP routes are
/// `billing_routes` in `platform`. It reaches role (is the caller a super-admin?) and
/// organization (is the caller a member, an admin?).
pub struct BillingModule {
    pub commands: Dispatcher<BillingCommandGroup>,
    pub queries: Dispatcher<BillingQueryGroup>,
    platform_roles: Arc<dyn PlatformRoles>,
    organizations: Arc<dyn OrganizationAccess>,
}

impl BillingModule {
    pub fn new(
        runtime: &CqrsRuntime,
        role: &RoleModule,
        organization: &OrganizationModule,
        environment: BillingEnvironment,
    ) -> Self {
        let database = runtime.database();
        let commands = billing_commands(BillingCommandDependencies {
            subscriptions: Arc::new(SubscriptionRepositoryLive::new(database.clone())),
            webhook_events: Arc::new(WebhookEventRepositoryLive::new(database.clone())),
            gateway: environment.gateway,
            event_bus: runtime.event_bus().clone(),
            unit_of_work: runtime.unit_of_work().clone(),
            clock: environment.clock,
            crypto: environment.crypto,
        });
        let queries = billing_queries(BillingQueryDependencies {
            database: database.clone(),
        });
        subscribe_stripe_webhook_event_adapter(runtime.event_bus(), &commands);
        Self {
            commands,
            queries,
            platform_roles: Arc::new(PlatformRolesLive::from_role_queries(&role.queries)),
            organizations: Arc::new(OrganizationAccessLive::from_organization_queries(
                &organization.queries,
            )),
        }
    }

    /// The checks behind the `billing` resource.
    pub fn policies(&self) -> PolicyContribution<AppAuthz> {
        billing_policies(
            Arc::clone(&self.platform_roles),
            Arc::clone(&self.organizations),
        )
    }

    /// Loads a `billing` resource for a scoped check: the organization id is the resource.
    pub fn resolver(&self) -> BoxResolver<AppAuthz, BillingResource> {
        billing_resolver()
    }
}
