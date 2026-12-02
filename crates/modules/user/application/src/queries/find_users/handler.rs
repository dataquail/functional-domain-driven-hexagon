use cqrs::HandlerResult;
use database::rows::UserRow;
use database::{Database, translate_database_errors};

use super::query::{FindUsersQuery, UserView, UsersPage};

/// The two statements run one after the other: inside a unit of work they share one connection.
#[tracing::instrument(name = "findUsersHandler", skip_all)]
pub async fn find_users_handler(
    database: &Database,
    query: FindUsersQuery,
) -> HandlerResult<FindUsersQuery> {
    let offset = (query.page - 1) * query.page_size;
    let rows: Vec<UserRow> = database
        .rows(
            r#"SELECT * FROM "user".users ORDER BY created_at DESC LIMIT $1 OFFSET $2"#,
            &[&query.page_size, &offset],
        )
        .await
        .map_err(translate_database_errors)?;
    let (total,): (i32,) = database
        .row(r#"SELECT COUNT(*)::int AS value FROM "user".users"#, &[])
        .await
        .map_err(translate_database_errors)?;

    Ok(UsersPage {
        users: rows.into_iter().map(UserView::from).collect(),
        page: query.page,
        page_size: query.page_size,
        total: i64::from(total),
    })
}
