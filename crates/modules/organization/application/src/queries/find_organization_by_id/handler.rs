use cqrs::HandlerResult;
use database::{Database, translate_database_errors};
use kernel::ddd::OrganizationId;
use uuid::Uuid;

use super::query::{FindOrganizationByIdQuery, OrganizationByIdView};

#[tracing::instrument(name = "findOrganizationByIdHandler", skip_all)]
pub async fn find_organization_by_id_handler(
    database: &Database,
    query: FindOrganizationByIdQuery,
) -> HandlerResult<FindOrganizationByIdQuery> {
    let row: Option<(Uuid,)> = database
        .maybe_row(
            r#"SELECT id FROM "organization".organizations WHERE id = $1"#,
            &[&query.organization_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(row.map(|(id,)| OrganizationByIdView {
        organization_id: OrganizationId::new(id),
    }))
}
