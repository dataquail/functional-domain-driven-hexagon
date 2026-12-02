use cqrs::HandlerResult;
use kernel::ports::{Clock, Crypto};
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops::{CreateInput, create};

use super::command::{CreateTodoCommand, TodoView};

/// The title is user-supplied content, so only the generated id reaches the span.
#[tracing::instrument(name = "createTodoHandler", skip_all, fields(todo.id))]
pub async fn create_todo_handler(
    todos: &dyn TodosRepository,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: CreateTodoCommand,
) -> HandlerResult<CreateTodoCommand> {
    let id = TodoId::new(crypto.random_uuid_v4());
    tracing::Span::current().record("todo.id", id.to_string());
    let todo = create(CreateInput {
        id,
        organization_id: command.organization_id,
        title: command.title,
        now: clock.now(),
    });
    todos.insert_one(&todo).await?;
    Ok(TodoView::from(todo))
}
