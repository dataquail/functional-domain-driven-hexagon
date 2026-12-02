use cqrs::HandlerResult;
use database::{Database, translate_database_errors};

use super::policy_query::{FindMembershipQuery, MembershipView};

#[tracing::instrument(name = "findMembershipHandler", skip_all)]
pub async fn find_membership_handler(
    database: &Database,
    query: FindMembershipQuery,
) -> HandlerResult<FindMembershipQuery> {
    let (count,): (i32,) = database
        .row(
            r#"SELECT COUNT(*)::int AS value FROM "organization".memberships
               WHERE user_id = $1 AND organization_id = $2"#,
            &[
                &query.user_id.into_uuid(),
                &query.organization_id.into_uuid(),
            ],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(MembershipView {
        is_member: count > 0,
    })
}
