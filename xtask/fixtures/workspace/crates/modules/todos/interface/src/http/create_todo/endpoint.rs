use todos_application::commands::create_todo::command::CreateTodoCommand;
use todos_application::commands::create_todo::handler::create_todo_handler;
use todos_domain::todo::errors::TodoError;

pub fn create_todo(title: String) -> Result<(), TodoError> {
    if create_todo_handler(CreateTodoCommand { title }) {
        Ok(())
    } else {
        Err(TodoError::TitleEmpty)
    }
}
