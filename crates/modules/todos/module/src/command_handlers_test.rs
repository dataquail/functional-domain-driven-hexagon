use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use todos_application::commands::TodoCommandGroup;
use todos_application::commands::complete_todo::command::CompleteTodoCommand;
use todos_application::commands::create_todo::command::CreateTodoCommand;
use todos_application::commands::delete_todo::command::DeleteTodoCommand;
use todos_application::commands::update_todo::command::UpdateTodoCommand;

#[test]
fn every_todo_command_can_travel_as_json() {
    let problems = check_serializable::<TodoCommandGroup>()
        .message::<CreateTodoCommand>()
        .message::<UpdateTodoCommand>()
        .message::<CompleteTodoCommand>()
        .message::<DeleteTodoCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
