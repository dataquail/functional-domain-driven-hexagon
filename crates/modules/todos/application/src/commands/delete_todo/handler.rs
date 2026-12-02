use cqrs::HandlerResult;
use todos_domain::ports::repositories::todos_repository::TodosRepository;

use super::command::{DeleteTodoCommand, DeleteTodoError};

#[tracing::instrument(name = "deleteTodoHandler", skip_all)]
pub async fn delete_todo_handler(
    todos: &dyn TodosRepository,
    command: DeleteTodoCommand,
) -> HandlerResult<DeleteTodoCommand> {
    todos
        .delete_one(command.organization_id, command.todo_id)
        .await
        .map_err(|failure| failure.map_expected(DeleteTodoError::from))
}
