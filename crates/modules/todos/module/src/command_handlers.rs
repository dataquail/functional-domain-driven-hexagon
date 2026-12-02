use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use todos_application::commands::complete_todo::command::CompleteTodoCommand;
use todos_application::commands::complete_todo::handler::complete_todo_handler;
use todos_application::commands::create_todo::command::CreateTodoCommand;
use todos_application::commands::create_todo::handler::create_todo_handler;
use todos_application::commands::delete_todo::command::DeleteTodoCommand;
use todos_application::commands::delete_todo::handler::delete_todo_handler;
use todos_application::commands::update_todo::command::UpdateTodoCommand;
use todos_application::commands::update_todo::handler::update_todo_handler;
use todos_application::commands::{TodoCommandGroup, TodoCommandHandlers};
use todos_domain::ports::repositories::todos_repository::TodosRepository;

/// A todo's title is user-supplied content, so it never reaches a span.
fn span_attributes() -> SpanAttributes<TodoCommandGroup> {
    SpanAttributes::new()
        .with(|command: &CreateTodoCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
            ]
        })
        .with(|command: &UpdateTodoCommand| {
            vec![
                ("todo.id", command.todo_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("todo.completed", command.completed.into()),
                ("user.id", command.user_id.to_string().into()),
            ]
        })
        .with(|command: &CompleteTodoCommand| {
            vec![
                ("todo.id", command.todo_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("user.id", command.user_id.to_string().into()),
            ]
        })
        .with(|command: &DeleteTodoCommand| {
            vec![
                ("todo.id", command.todo_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("user.id", command.user_id.to_string().into()),
            ]
        })
}

pub struct TodoCommandDependencies {
    pub todos: Arc<dyn TodosRepository>,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

type Deps = Arc<TodoCommandDependencies>;

/// One clone of the dependencies per handler closure.
fn shared(deps: &Deps) -> impl Fn() -> Deps + use<> {
    let deps = Arc::clone(deps);
    move || Arc::clone(&deps)
}

/// This module's slice of the write-side dispatch surface.
pub fn todo_commands(dependencies: TodoCommandDependencies) -> Dispatcher<TodoCommandGroup> {
    let deps: Deps = Arc::new(dependencies);
    let (create, update, complete, delete) =
        (shared(&deps), shared(&deps), shared(&deps), shared(&deps));
    Dispatcher::new(
        handlers_of(TodoCommandHandlers {
            create_todo: handler(move |command: CreateTodoCommand| {
                let deps = create();
                async move {
                    create_todo_handler(&*deps.todos, &*deps.clock, &*deps.crypto, command).await
                }
            }),
            update_todo: handler(move |command: UpdateTodoCommand| {
                let deps = update();
                async move { update_todo_handler(&*deps.todos, &*deps.clock, command).await }
            }),
            complete_todo: handler(move |command: CompleteTodoCommand| {
                let deps = complete();
                async move { complete_todo_handler(&*deps.todos, &*deps.clock, command).await }
            }),
            delete_todo: handler(move |command: DeleteTodoCommand| {
                let deps = delete();
                async move { delete_todo_handler(&*deps.todos, command).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
