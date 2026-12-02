use todos_application::commands::create_todo::command::CreateTodoCommand;
use todos_imports::user_access_domain_events;

pub fn on_user_created() -> CreateTodoCommand {
    CreateTodoCommand { title: user_access_domain_events::NAME.to_owned() }
}
