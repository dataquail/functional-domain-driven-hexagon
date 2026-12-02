pub mod create_user;
pub mod delete_user;

cqrs::command_group! {
    pub struct UserCommandGroup;
    pub struct UserCommandHandlers {
        create_user: create_user::command::CreateUserCommand,
        delete_user: delete_user::command::DeleteUserCommand,
    }
}
