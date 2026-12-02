use std::rc::Rc;
use std::sync::Arc;

use cqrs::{BusOptions, Write};
use wallet_module::platform::{WalletCommandGroup, WalletModule, wallet_event_span_attributes};

use super::{ModuleEntry, ModuleParts, Modules};
use crate::application::AssemblyError;

pub(crate) fn wallet(modules: &Modules<'_>) -> Rc<WalletModule> {
    modules.get_or_build(|modules| {
        WalletModule::new(
            modules.runtime,
            Arc::clone(&modules.clock),
            Arc::clone(&modules.crypto),
        )
    })
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<WalletCommandGroup>()
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    Ok(ModuleParts {
        command_tables: vec![wallet(modules).commands.table()],
        declare_commands: Some(declare_commands),
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: wallet_event_span_attributes,
    assemble,
};
