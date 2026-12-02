use std::rc::Rc;
use std::sync::Arc;

use cqrs::{BusOptions, Read, Write};
use user_module::platform::{
    UserCommandGroup, UserModule, UserQueryGroup, user_event_span_attributes, user_routes,
};

use super::{ModuleEntry, ModuleParts, Modules};
use crate::application::AssemblyError;

pub(crate) fn user(modules: &Modules<'_>) -> Rc<UserModule> {
    modules.get_or_build(|modules| {
        UserModule::new(
            modules.runtime,
            Arc::clone(&modules.clock),
            Arc::clone(&modules.crypto),
        )
    })
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<UserCommandGroup>()
}

fn declare_queries(options: BusOptions<Read>) -> BusOptions<Read> {
    options.declared_in::<UserQueryGroup>()
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    let user = user(modules);
    Ok(ModuleParts {
        command_tables: vec![user.commands.table()],
        query_tables: vec![user.queries.table()],
        declare_commands: Some(declare_commands),
        declare_queries: Some(declare_queries),
        routes: Some(user_routes),
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: user_event_span_attributes,
    assemble,
};
