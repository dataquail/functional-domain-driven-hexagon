use std::sync::Arc;

use billing_module::platform::{
    BillingCommandGroup, BillingEnvironment, BillingModule, BillingQueryGroup, BillingResource,
    billing_event_span_attributes, billing_routes,
};
use cqrs::{BusOptions, Read, Write};

use super::organization::organization;
use super::role::role;
use super::{ModuleEntry, ModuleParts, Modules, resolver};
use crate::application::AssemblyError;

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<BillingCommandGroup>()
}

fn declare_queries(options: BusOptions<Read>) -> BusOptions<Read> {
    options.declared_in::<BillingQueryGroup>()
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    let built = organization(modules);
    let organization = built.as_ref().as_ref().map_err(Clone::clone)?;
    let billing = BillingModule::new(
        modules.runtime,
        &role(modules),
        organization,
        BillingEnvironment {
            clock: Arc::clone(&modules.clock),
            crypto: Arc::clone(&modules.crypto),
            gateway: Arc::clone(&modules.adapters.billing_gateway),
        },
    );
    Ok(ModuleParts {
        command_tables: vec![billing.commands.table()],
        query_tables: vec![billing.queries.table()],
        declare_commands: Some(declare_commands),
        declare_queries: Some(declare_queries),
        routes: Some(billing_routes),
        policies: vec![billing.policies()],
        resolvers: vec![resolver::<BillingResource>(billing.resolver())],
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: billing_event_span_attributes,
    assemble,
};
