use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use user_application::commands::UserCommandGroup;
use user_application::commands::create_user::command::CreateUserCommand;
use user_application::commands::delete_user::command::DeleteUserCommand;

#[test]
fn every_user_command_can_travel_as_json() {
    let problems = check_serializable::<UserCommandGroup>()
        .message::<CreateUserCommand>()
        .message::<DeleteUserCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
