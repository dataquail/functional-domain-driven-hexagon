use crate::commands::create_todo::command::CreateTodoCommand;

pub fn on_todo_created_handler() -> CreateTodoCommand {
    CreateTodoCommand { title: String::new() }
}
