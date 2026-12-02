pub mod complete_todo;
pub mod create_todo;
pub mod delete_todo;
pub mod update_todo;

cqrs::command_group! {
    pub struct TodoCommandGroup;
    pub struct TodoCommandHandlers {
        create_todo: create_todo::command::CreateTodoCommand,
        update_todo: update_todo::command::UpdateTodoCommand,
        complete_todo: complete_todo::command::CompleteTodoCommand,
        delete_todo: delete_todo::command::DeleteTodoCommand,
    }
}
