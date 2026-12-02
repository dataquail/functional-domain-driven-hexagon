pub mod create_todo;

cqrs::command_group! {
    pub struct TodosCommandGroup;
    pub struct TodosCommandHandlers {
        create_todo: create_todo::command::CreateTodoCommand,
    }
}
