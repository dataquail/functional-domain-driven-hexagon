use cqrs::HandlerResult;
use database::rows::PlatformRoleRow;
use database::{Database, translate_database_errors};

use super::policy_query::{FindUserRolesQuery, UserRolesView};

/// Dispatched by consumers' ACL adapters during a command's authorization; the client joins the
/// command's ambient transaction on its own.
#[tracing::instrument(name = "findUserRolesHandler", skip_all)]
pub async fn find_user_roles_handler(
    database: &Database,
    query: FindUserRolesQuery,
) -> HandlerResult<FindUserRolesQuery> {
    let user_id = query.user_id.into_uuid();
    let rows: Vec<PlatformRoleRow> = database
        .rows(
            "SELECT user_id, role, granted_at FROM platform.roles \
             WHERE user_id = $1 ORDER BY granted_at ASC",
            &[&user_id],
        )
        .await
        .map_err(translate_database_errors)?;

    Ok(UserRolesView {
        user_id: query.user_id,
        roles: rows.into_iter().map(|row| row.role).collect(),
    })
}
