use cqrs::HandlerResult;
use database::rows::TodoRow;
use database::{Database, translate_database_errors};
use todos_domain::todo::id::TodoId;

use super::query::{ListTodosQuery, ListTodosResultView, ListTodosTodoView};

fn to_view(row: TodoRow) -> ListTodosTodoView {
    ListTodosTodoView {
        id: TodoId::new(row.id),
        title: row.title,
        completed: row.completed,
    }
}

#[tracing::instrument(name = "listTodosHandler", skip_all)]
pub async fn list_todos_handler(
    database: &Database,
    query: ListTodosQuery,
) -> HandlerResult<ListTodosQuery> {
    let rows: Vec<TodoRow> = database
        .rows(
            "SELECT * FROM todos.todos WHERE organization_id = $1 ORDER BY created_at DESC",
            &[&query.organization_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(ListTodosResultView {
        todos: rows.into_iter().map(to_view).collect(),
    })
}
