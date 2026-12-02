use cqrs::HandlerResult;
use database::{Database, translate_database_errors};
use kernel::ddd::UserId;
use uuid::Uuid;

use super::query::{FindUserIdByEmailQuery, UserIdByEmail};

#[tracing::instrument(name = "findUserIdByEmailHandler", skip_all)]
pub async fn find_user_id_by_email_handler(
    database: &Database,
    query: FindUserIdByEmailQuery,
) -> HandlerResult<FindUserIdByEmailQuery> {
    let row: Option<(Uuid,)> = database
        .maybe_row(
            r#"SELECT id FROM "user".users WHERE email = $1"#,
            &[&query.email],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(UserIdByEmail(row.map(|(id,)| UserId::new(id))))
}
