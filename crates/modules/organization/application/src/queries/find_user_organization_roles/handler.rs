use cqrs::HandlerResult;
use database::rows::OrganizationRoleRow;
use database::{Database, translate_database_errors};

use super::policy_query::{FindUserOrganizationRolesQuery, UserOrganizationRolesView};

#[tracing::instrument(name = "findUserOrganizationRolesHandler", skip_all)]
pub async fn find_user_organization_roles_handler(
    database: &Database,
    query: FindUserOrganizationRolesQuery,
) -> HandlerResult<FindUserOrganizationRolesQuery> {
    let rows: Vec<OrganizationRoleRow> = database
        .rows(
            r#"SELECT organization_id, user_id, role, issued_by, created_at
               FROM "organization".organization_roles
               WHERE user_id = $1 AND organization_id = $2
               ORDER BY created_at ASC"#,
            &[
                &query.user_id.into_uuid(),
                &query.organization_id.into_uuid(),
            ],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(UserOrganizationRolesView {
        user_id: query.user_id,
        organization_id: query.organization_id,
        roles: rows.into_iter().map(|row| row.role).collect(),
    })
}
