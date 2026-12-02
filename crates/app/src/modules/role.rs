use std::rc::Rc;

use cqrs::{BusOptions, Write};
use role_module::platform::{RoleCommandGroup, RoleModule, role_event_span_attributes};

use super::{ModuleEntry, ModuleParts, Modules};
use crate::application::AssemblyError;

pub(crate) fn role(modules: &Modules<'_>) -> Rc<RoleModule> {
    modules.get_or_build(|modules| RoleModule::new(modules.runtime))
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<RoleCommandGroup>()
}

/// Role's query group is a policy-query: its consumers' ACL adapters resolve `role.queries`
/// directly, so no bus routes or declares it.
fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    Ok(ModuleParts {
        command_tables: vec![role(modules).commands.table()],
        declare_commands: Some(declare_commands),
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: role_event_span_attributes,
    assemble,
};
