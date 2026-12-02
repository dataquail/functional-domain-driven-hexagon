use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, EventBus, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use unit_of_work::UnitOfWork;
use user_application::commands::create_user::command::CreateUserCommand;
use user_application::commands::create_user::handler::create_user_handler;
use user_application::commands::delete_user::command::DeleteUserCommand;
use user_application::commands::delete_user::handler::delete_user_handler;
use user_application::commands::{UserCommandGroup, UserCommandHandlers};
use user_domain::ports::repositories::user_repository::UserRepository;

/// Every field of `CreateUserCommand` is PII, so it contributes nothing; its handler annotates
/// the generated id itself.
fn span_attributes() -> SpanAttributes<UserCommandGroup> {
    SpanAttributes::new()
        .with(|command: &DeleteUserCommand| vec![("user.id", command.user_id.to_string().into())])
}

pub struct UserCommandDependencies {
    pub users: Arc<dyn UserRepository>,
    pub event_bus: EventBus,
    pub unit_of_work: UnitOfWork,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

/// This module's slice of the write-side dispatch surface.
pub fn user_commands(dependencies: UserCommandDependencies) -> Dispatcher<UserCommandGroup> {
    let dependencies = Arc::new(dependencies);
    let create = Arc::clone(&dependencies);
    Dispatcher::new(
        handlers_of(UserCommandHandlers {
            create_user: handler(move |command: CreateUserCommand| {
                let deps = Arc::clone(&create);
                async move {
                    create_user_handler(
                        &*deps.users,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            delete_user: handler(move |command: DeleteUserCommand| {
                let deps = Arc::clone(&dependencies);
                async move {
                    delete_user_handler(&*deps.users, &deps.event_bus, &deps.unit_of_work, command)
                        .await
                }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
