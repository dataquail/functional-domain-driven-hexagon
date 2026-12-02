use std::rc::Rc;
use std::sync::Arc;

use axum::Router;
use cqrs::{BusOptions, DuplicateSubscriptionName, EventSpanAttributes, Read, Write};
use platform_infra::http::UnknownEndpoint;
use todos_module::platform::{
    TodoCollectionResource, TodoCommandGroup, TodoQueryGroup, TodoResource, TodosEnvironment,
    TodosModule, cli_todos_routes, todos_routes,
};

use super::organization::organization;
use super::role::role;
use super::{ModuleEntry, ModuleParts, Modules, resolver};
use crate::application::AssemblyError;
use crate::state::AppState;

/// Memoized as a `Result`, because the organization module it reaches may fail to build.
pub(crate) fn todos(modules: &Modules<'_>) -> Rc<Result<TodosModule, DuplicateSubscriptionName>> {
    modules.get_or_build(|modules| {
        let built = organization(modules);
        let organization = built.as_ref().as_ref().map_err(Clone::clone)?;
        Ok(TodosModule::new(
            modules.runtime,
            organization,
            &role(modules),
            TodosEnvironment {
                clock: Arc::clone(&modules.clock),
                crypto: Arc::clone(&modules.crypto),
            },
        ))
    })
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<TodoCommandGroup>()
}

fn declare_queries(options: BusOptions<Read>) -> BusOptions<Read> {
    options.declared_in::<TodoQueryGroup>()
}

fn routes(router: Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint> {
    cli_todos_routes(todos_routes(router)?)
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    let built = todos(modules);
    let todos = built.as_ref().as_ref().map_err(Clone::clone)?;
    Ok(ModuleParts {
        command_tables: vec![todos.commands.table()],
        query_tables: vec![todos.queries.table()],
        declare_commands: Some(declare_commands),
        declare_queries: Some(declare_queries),
        routes: Some(routes),
        policies: vec![todos.policies()],
        resolvers: vec![
            resolver::<TodoCollectionResource>(todos.collection_resolver()),
            resolver::<TodoResource>(todos.resolver()),
        ],
        ..ModuleParts::default()
    })
}

/// Todos emits no domain events.
pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: EventSpanAttributes::new,
    assemble,
};
