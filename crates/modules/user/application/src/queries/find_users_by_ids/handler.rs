use cqrs::HandlerResult;
use database::rows::UserRow;
use database::{Database, translate_database_errors, uuid_array};

use super::query::FindUsersByIdsQuery;
use crate::queries::find_users::query::UserView;

#[tracing::instrument(name = "findUsersByIdsHandler", skip_all)]
pub async fn find_users_by_ids_handler(
    database: &Database,
    query: FindUsersByIdsQuery,
) -> HandlerResult<FindUsersByIdsQuery> {
    if query.ids.is_empty() {
        return Ok(Vec::new());
    }
    let ids = uuid_array(query.ids.iter().map(|id| id.into_uuid()));
    let rows: Vec<UserRow> = database
        .rows(
            r#"SELECT * FROM "user".users WHERE id = ANY($1::uuid[]) ORDER BY created_at ASC"#,
            &[&ids],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(rows.into_iter().map(UserView::from).collect())
}
