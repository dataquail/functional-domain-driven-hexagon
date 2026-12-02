use std::rc::Rc;
use std::sync::Arc;

use axum::Router;
use cqrs::{BusOptions, DuplicateSubscriptionName, Read, Write};
use organization_module::module::OrganizationEnvironment;
use organization_module::platform::{
    OrganizationCommandGroup, OrganizationModule, OrganizationQueryGroup, OrganizationResource,
    cli_organization_routes, organization_event_span_attributes, organization_routes,
};
use platform_infra::http::UnknownEndpoint;

use super::role::role;
use super::user::user;
use super::{ModuleEntry, ModuleParts, Modules, resolver};
use crate::application::AssemblyError;
use crate::state::AppState;

/// Memoized as a `Result`, so a module that cannot be built fails assembly once, wherever asked.
pub(crate) fn organization(
    modules: &Modules<'_>,
) -> Rc<Result<OrganizationModule, DuplicateSubscriptionName>> {
    modules.get_or_build(|modules| {
        OrganizationModule::new(
            modules.runtime,
            &role(modules),
            &user(modules),
            OrganizationEnvironment {
                clock: Arc::clone(&modules.clock),
                crypto: Arc::clone(&modules.crypto),
                mailer: Arc::clone(&modules.mailer),
                app_url: modules.config.app_url.clone(),
            },
        )
    })
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<OrganizationCommandGroup>()
}

/// Unlike role's, this group is routed whole, its two policy-queries included.
fn declare_queries(options: BusOptions<Read>) -> BusOptions<Read> {
    options.declared_in::<OrganizationQueryGroup>()
}

fn routes(router: Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint> {
    cli_organization_routes(organization_routes(router)?)
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    let built = organization(modules);
    let organization = built.as_ref().as_ref().map_err(Clone::clone)?;
    Ok(ModuleParts {
        command_tables: vec![organization.commands.table()],
        query_tables: vec![organization.queries.table()],
        declare_commands: Some(declare_commands),
        declare_queries: Some(declare_queries),
        routes: Some(routes),
        policies: vec![organization.policies()],
        resolvers: vec![resolver::<OrganizationResource>(organization.resolver())],
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: organization_event_span_attributes,
    assemble,
};
