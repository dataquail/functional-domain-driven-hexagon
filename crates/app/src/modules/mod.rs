//! One file per module, and one list. A module's file says how to build it (asking `Modules`
//! for any module it reaches) and what it contributes to the buses and the router.

mod auth;
mod role;
mod user;

use axum::Router;
use cqrs::{BusOptions, DispatchTable, EventSpanAttributes, Read, Write};
use platform_infra::http::UnknownEndpoint;

pub(crate) use crate::memo::Modules;
use crate::state::AppState;

/// Every module of the application. Adding one is a line here, a `mod` line above and its file.
pub(crate) const APPLICATION_MODULES: &[ModuleEntry] = &[role::ENTRY, user::ENTRY, auth::ENTRY];

pub(crate) type Routes = fn(Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint>;

/// Routes that close over what the module built (its http deps), mounted once.
pub(crate) type Http =
    Box<dyn FnOnce(Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint>>;

pub(crate) struct ModuleEntry {
    /// Read before the runtime exists: the event bus is built with every module's extractors.
    pub event_span_attributes: fn() -> EventSpanAttributes,
    pub assemble: fn(&Modules<'_>) -> ModuleParts,
}

/// What one module adds to the application. A table the bus routes comes with the group that
/// declares it, so a bus missing a handler refuses to build.
#[derive(Default)]
pub(crate) struct ModuleParts {
    pub command_tables: Vec<DispatchTable<Write>>,
    pub query_tables: Vec<DispatchTable<Read>>,
    pub declare_commands: Option<fn(BusOptions<Write>) -> BusOptions<Write>>,
    pub declare_queries: Option<fn(BusOptions<Read>) -> BusOptions<Read>>,
    pub routes: Option<Routes>,
    pub http: Option<Http>,
}
