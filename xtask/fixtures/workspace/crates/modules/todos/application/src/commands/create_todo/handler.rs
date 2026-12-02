use todos_domain::todo::id::TodoId;
use todos_domain::todo::root_ops;

use super::command::CreateTodoCommand;

pub fn create_todo_handler(command: CreateTodoCommand) -> bool {
    root_ops::create(TodoId(1), command.title).is_ok()
}
