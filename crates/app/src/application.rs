use std::sync::Arc;

use axum::Router;
use cqrs::{BusOptions, CommandBus, EventSpanAttributes, QueryBus, WiringError};
use database::Database;
use kernel::ports::{AppAuthz, Clock, Crypto, HasPermissions};
use platform_infra::auth::Authenticator;
use platform_infra::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions, EventQueue};
use platform_infra::http::{UnknownEndpoint, api_router};
use platform_infra::runtime::{SystemClock, SystemCrypto};

use crate::modules::{APPLICATION_MODULES, ModuleParts, Modules};
use crate::state::AppState;

/// The third-party seams a composition root picks (the billing gateway joins here). None yet.
#[derive(Default)]
pub struct ApplicationAdapters {}

/// What differs between composition roots: the database, how a caller is authenticated, the
/// clock and randomness, where relayed events go, and the third-party adapters.
pub struct ApplicationEnvironment {
    pub database: Database,
    pub authenticator: Arc<dyn Authenticator>,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
    pub queue: EventQueue,
    pub adapters: ApplicationAdapters,
}

impl ApplicationEnvironment {
    /// The system clock and randomness, events delivered in process.
    pub fn new(database: Database, authenticator: Arc<dyn Authenticator>) -> Self {
        Self {
            database,
            authenticator,
            clock: Arc::new(SystemClock),
            crypto: Arc::new(SystemCrypto),
            queue: EventQueue::InProcess,
            adapters: ApplicationAdapters::default(),
        }
    }
}

pub struct Application {
    pub router: Router,
    pub command_bus: CommandBus,
    pub query_bus: QueryBus,
    pub runtime: CqrsRuntime,
}

#[derive(Debug, thiserror::Error)]
pub enum AssemblyError {
    #[error(transparent)]
    Wiring(#[from] WiringError),
    #[error(transparent)]
    Endpoint(#[from] UnknownEndpoint),
    #[error("{0}")]
    Policies(String),
}

fn event_span_attributes() -> EventSpanAttributes {
    APPLICATION_MODULES
        .iter()
        .fold(EventSpanAttributes::new(), |all, module| {
            all.merge((module.event_span_attributes)())
        })
}

fn permissions() -> Result<HasPermissions, AssemblyError> {
    let policies = authz::PolicyRegistry::<AppAuthz>::new([])
        .map_err(|duplicate| AssemblyError::Policies(duplicate.to_string()))?;
    Ok(HasPermissions::new(
        policies,
        authz::ResourceResolverRegistry::new(),
    ))
}

/// Builds the runtime, every module once, the buses over the tables they route (refusing to
/// build when a declared tag has no handler), and the router over their endpoints.
pub fn build_application(
    environment: ApplicationEnvironment,
) -> Result<Application, AssemblyError> {
    let runtime = CqrsRuntime::new(
        environment.database.clone(),
        CqrsRuntimeOptions {
            event_span_attributes: event_span_attributes(),
            queue: environment.queue.clone(),
        },
    );
    let modules = Modules::new(
        &runtime,
        Arc::clone(&environment.clock),
        Arc::clone(&environment.crypto),
    );
    let parts: Vec<ModuleParts> = APPLICATION_MODULES
        .iter()
        .map(|module| (module.assemble)(&modules))
        .collect();

    let command_options = parts
        .iter()
        .filter_map(|part| part.declare_commands)
        .fold(BusOptions::new(), |options, declare| declare(options));
    let query_options = parts
        .iter()
        .filter_map(|part| part.declare_queries)
        .fold(BusOptions::new(), |options, declare| declare(options));
    let routes = parts
        .iter()
        .filter_map(|part| part.routes)
        .try_fold(Router::new(), |router, routes| routes(router))?;
    let (command_tables, query_tables): (Vec<_>, Vec<_>) = parts
        .into_iter()
        .map(|part| (part.command_tables, part.query_tables))
        .unzip();
    let command_bus = runtime.command_bus(command_tables.into_iter().flatten(), command_options)?;
    let query_bus = runtime.query_bus(query_tables.into_iter().flatten(), query_options)?;

    let state = AppState {
        command_bus: command_bus.clone(),
        query_bus: query_bus.clone(),
        authenticator: Arc::clone(&environment.authenticator),
        permissions: permissions()?,
    };

    Ok(Application {
        router: api_router(routes).with_state(state),
        command_bus,
        query_bus,
        runtime,
    })
}
