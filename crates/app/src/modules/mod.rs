//! One file per module, and one list. A module's file says how to build it (asking `Modules`
//! for any module it reaches) and what it contributes to the buses and the router.

mod auth;
mod billing;
mod organization;
mod role;
mod todos;
mod user;
mod wallet;

use authz::{
    BoxResolver, DuplicateResolver, PolicyContribution, ResourceResolverRegistry, ScopedResource,
};
use axum::Router;
use cqrs::{BusOptions, DispatchTable, EventSpanAttributes, Read, Write};
use kernel::ports::AppAuthz;
use platform_infra::http::UnknownEndpoint;

use crate::application::AssemblyError;
pub(crate) use crate::memo::Modules;
use crate::state::AppState;

/// Every module of the application. Adding one is a line here, a `mod` line above and its file.
pub(crate) const APPLICATION_MODULES: &[ModuleEntry] = &[
    role::ENTRY,
    user::ENTRY,
    auth::ENTRY,
    organization::ENTRY,
    billing::ENTRY,
    wallet::ENTRY,
    todos::ENTRY,
];

pub(crate) type Routes = fn(Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint>;

/// Routes that close over what the module built (its http deps), mounted once.
pub(crate) type Http =
    Box<dyn FnOnce(Router<AppState>) -> Result<Router<AppState>, UnknownEndpoint>>;

pub(crate) struct ModuleEntry {
    /// Read before the runtime exists: the event bus is built with every module's extractors.
    pub event_span_attributes: fn() -> EventSpanAttributes,
    /// A module that cannot be built (a duplicate subscription) fails assembly here.
    pub assemble: fn(&Modules<'_>) -> Result<ModuleParts, AssemblyError>,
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
    /// The checks a module registers for its resources; folded into one `PolicyRegistry`.
    pub policies: Vec<PolicyContribution<AppAuthz>>,
    /// How a module's scoped resources are loaded; built with [`resolver`].
    pub resolvers: Vec<ResolverRegistration>,
}

/// One resource's resolver, typed by its resource until the registry erases it.
pub(crate) type ResolverRegistration = Box<
    dyn FnOnce(
        ResourceResolverRegistry<AppAuthz>,
    ) -> Result<ResourceResolverRegistry<AppAuthz>, DuplicateResolver>,
>;

/// Registers `resolver` for resource `R` when the registry is assembled.
pub(crate) fn resolver<R: ScopedResource>(
    resolver: BoxResolver<AppAuthz, R>,
) -> ResolverRegistration {
    Box::new(move |registry| registry.register::<R>(resolver))
}
