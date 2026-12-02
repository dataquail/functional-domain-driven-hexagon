use std::sync::Arc;

use cqrs::Dispatcher;
use kernel::ports::{Clock, Crypto};
use platform_infra::cqrs_runtime::CqrsRuntime;
use user_application::commands::UserCommandGroup;
use user_application::queries::UserQueryGroup;
use user_infrastructure::repositories::user::repository_live::UserRepositoryLive;

use crate::command_handlers::{UserCommandDependencies, user_commands};
use crate::query_handlers::user_queries;

/// The user module's dispatch surfaces. Its HTTP routes are `user_routes` in `platform`. It
/// reaches no other module.
pub struct UserModule {
    pub commands: Dispatcher<UserCommandGroup>,
    pub queries: Dispatcher<UserQueryGroup>,
}

impl UserModule {
    pub fn new(runtime: &CqrsRuntime, clock: Arc<dyn Clock>, crypto: Arc<dyn Crypto>) -> Self {
        Self {
            commands: user_commands(UserCommandDependencies {
                users: Arc::new(UserRepositoryLive::new(runtime.database().clone())),
                event_bus: runtime.event_bus().clone(),
                unit_of_work: runtime.unit_of_work().clone(),
                clock,
                crypto,
            }),
            queries: user_queries(runtime.database()),
        }
    }
}
