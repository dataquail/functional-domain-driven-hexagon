use cqrs::HandlerResult;
use kernel::ddd::Spec;
use kernel::ports::Clock;
use todos_domain::ports::repositories::todos_repository::TodosRepository;
use todos_domain::todo::errors::TodoNotFound;
use todos_domain::todo::root_ops::{UpdateInput, update};
use todos_domain::todo::specification::{for_organization, with_id};

use super::command::{UpdateTodoCommand, UpdateTodoError};
use crate::commands::create_todo::command::TodoView;

#[tracing::instrument(name = "updateTodoHandler", skip_all)]
pub async fn update_todo_handler(
    todos: &dyn TodosRepository,
    clock: &dyn Clock,
    command: UpdateTodoCommand,
) -> HandlerResult<UpdateTodoCommand> {
    let existing = todos
        .find_one(&Spec::and([
            with_id(command.todo_id),
            for_organization(command.organization_id),
        ]))
        .await
        .map_err(|failure| failure.map_expected(UpdateTodoError::from))?
        .ok_or_else(|| {
            UpdateTodoError::from(TodoNotFound {
                todo_id: command.todo_id,
            })
        })?;
    let updated = update(
        &existing,
        UpdateInput {
            title: command.title,
            completed: command.completed,
            now: clock.now(),
        },
    );
    todos
        .update_one(&updated)
        .await
        .map_err(|failure| failure.map_expected(UpdateTodoError::from))?;
    Ok(TodoView::from(updated))
}
