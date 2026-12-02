use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;
use todos_application::queries::find_todo_organization::handler::find_todo_organization_handler;
use todos_application::queries::find_todo_organization::query::FindTodoOrganizationQuery;
use todos_application::queries::list_todos::handler::list_todos_handler;
use todos_application::queries::list_todos::query::ListTodosQuery;
use todos_application::queries::{TodoQueryGroup, TodoQueryHandlers};

fn span_attributes() -> SpanAttributes<TodoQueryGroup> {
    SpanAttributes::new()
        .with(|query: &ListTodosQuery| {
            vec![("organization.id", query.organization_id.to_string().into())]
        })
        .with(|query: &FindTodoOrganizationQuery| {
            vec![
                (
                    "query.organizationId",
                    query.organization_id.to_string().into(),
                ),
                ("query.todoId", query.todo_id.to_string().into()),
            ]
        })
}

/// This module's slice of the read-side dispatch surface; `FindTodoOrganizationQuery` also
/// resolves the module's own `todo` resource.
pub fn todo_queries(database: Database) -> Dispatcher<TodoQueryGroup> {
    let (list, find) = (database.clone(), database);
    Dispatcher::new(
        handlers_of(TodoQueryHandlers {
            list_todos: handler(move |query: ListTodosQuery| {
                let database = list.clone();
                async move { list_todos_handler(&database, query).await }
            }),
            find_todo_organization: handler(move |query: FindTodoOrganizationQuery| {
                let database = find.clone();
                async move { find_todo_organization_handler(&database, query).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
