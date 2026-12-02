pub mod find_todo_organization;
pub mod list_todos;

// `FindTodoOrganizationQuery` is dispatched by this module's own `todo` resolver; `ListTodosQuery`
// by its endpoints.
cqrs::query_group! {
    pub struct TodoQueryGroup;
    pub struct TodoQueryHandlers {
        list_todos: list_todos::query::ListTodosQuery,
        find_todo_organization: find_todo_organization::query::FindTodoOrganizationQuery,
    }
}
