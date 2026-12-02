use cqrs::HandlerResult;
use kernel::ddd::Spec;
use kernel::ports::Clock;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::TodoNotFound;
use todos_domain::todo::root_ops::complete;
use todos_domain::todo::specification::{for_organization, with_id};

use super::command::{CompleteTodoCommand, CompleteTodoError};
use crate::commands::create_todo::command::TodoView;

#[tracing::instrument(name = "completeTodoHandler", skip_all)]
pub async fn complete_todo_handler(
    todos: &dyn TodosRepository,
    clock: &dyn Clock,
    command: CompleteTodoCommand,
) -> HandlerResult<CompleteTodoCommand> {
    let existing = todos
        .find_one(&Spec::and([
            with_id(command.todo_id),
            for_organization(command.organization_id),
        ]))
        .await
        .map_err(|failure| failure.map_expected(CompleteTodoError::from))?
        .ok_or_else(|| {
            CompleteTodoError::from(TodoNotFound {
                todo_id: command.todo_id,
            })
        })?;
    let completed = complete(&existing, clock.now());
    todos
        .update_one(&completed)
        .await
        .map_err(|failure| failure.map_expected(CompleteTodoError::from))?;
    Ok(TodoView::from(completed))
}
