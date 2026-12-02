use std::sync::Arc;

use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use kernel::ports::HasPermissions;
use platform_infra::auth::Authenticator;

/// What an endpoint may extract: the app-wide buses, the caller's authenticator and the
/// permission check.
#[derive(Clone)]
pub struct AppState {
    pub command_bus: CommandBus,
    pub query_bus: QueryBus,
    pub authenticator: Arc<dyn Authenticator>,
    pub permissions: HasPermissions,
}

impl FromRef<AppState> for CommandBus {
    fn from_ref(state: &AppState) -> Self {
        state.command_bus.clone()
    }
}

impl FromRef<AppState> for QueryBus {
    fn from_ref(state: &AppState) -> Self {
        state.query_bus.clone()
    }
}

impl FromRef<AppState> for Arc<dyn Authenticator> {
    fn from_ref(state: &AppState) -> Self {
        Arc::clone(&state.authenticator)
    }
}

impl FromRef<AppState> for HasPermissions {
    fn from_ref(state: &AppState) -> Self {
        state.permissions.clone()
    }
}
