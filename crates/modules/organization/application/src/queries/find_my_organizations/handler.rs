use cqrs::HandlerResult;
use database::{Database, translate_database_errors};
use kernel::ddd::OrganizationId;
use time::OffsetDateTime;
use uuid::Uuid;

use super::query::{FindMyOrganizationsQuery, MyOrganizationView, MyOrganizationsView};

struct MyOrganizationRow {
    id: Uuid,
    name: String,
    created_at: OffsetDateTime,
    updated_at: OffsetDateTime,
    deleted_at: Option<OffsetDateTime>,
    is_admin: bool,
}

database::impl_from_row!(MyOrganizationRow {
    id,
    name,
    created_at,
    updated_at,
    deleted_at,
    is_admin
});

#[tracing::instrument(name = "findMyOrganizationsHandler", skip_all)]
pub async fn find_my_organizations_handler(
    database: &Database,
    query: FindMyOrganizationsQuery,
) -> HandlerResult<FindMyOrganizationsQuery> {
    let rows: Vec<MyOrganizationRow> = database
        .rows(
            r#"SELECT o.*,
                 EXISTS (
                   SELECT 1 FROM "organization".organization_roles r
                   WHERE r.organization_id = o.id AND r.user_id = $1 AND r.role = 'admin'
                 ) AS is_admin
               FROM "organization".memberships m
               JOIN "organization".organizations o ON o.id = m.organization_id
               WHERE m.user_id = $1 AND o.deleted_at IS NULL
               ORDER BY o.created_at DESC"#,
            &[&query.user_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(MyOrganizationsView {
        organizations: rows
            .into_iter()
            .map(|row| MyOrganizationView {
                id: OrganizationId::new(row.id),
                name: row.name,
                created_at: row.created_at,
                updated_at: row.updated_at,
                deleted_at: row.deleted_at,
                is_admin: row.is_admin,
            })
            .collect(),
    })
}
