use cqrs::HandlerResult;
use database::{Database, translate_database_errors};
use kernel::ddd::OrganizationId;
use uuid::Uuid;

use super::query::{FindTodoOrganizationQuery, TodoOrganizationView};

#[tracing::instrument(name = "findTodoOrganizationHandler", skip_all)]
pub async fn find_todo_organization_handler(
    database: &Database,
    query: FindTodoOrganizationQuery,
) -> HandlerResult<FindTodoOrganizationQuery> {
    let row: Option<(Uuid,)> = database
        .maybe_row(
            "SELECT organization_id FROM todos.todos WHERE id = $1 AND organization_id = $2",
            &[
                &query.todo_id.into_uuid(),
                &query.organization_id.into_uuid(),
            ],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(row.map(|(organization_id,)| TodoOrganizationView {
        organization_id: OrganizationId::new(organization_id),
    }))
}
