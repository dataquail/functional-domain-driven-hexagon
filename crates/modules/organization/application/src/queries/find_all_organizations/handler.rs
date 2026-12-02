use cqrs::HandlerResult;
use database::rows::OrganizationRow;
use database::{Database, translate_database_errors};

use super::query::{FindAllOrganizationsQuery, OrganizationView, OrganizationsPage};

const ACTIVE_ONLY: &str = "WHERE deleted_at IS NULL";

/// The two statements run one after the other: inside a unit of work they share one connection.
#[tracing::instrument(name = "findAllOrganizationsHandler", skip_all)]
pub async fn find_all_organizations_handler(
    database: &Database,
    query: FindAllOrganizationsQuery,
) -> HandlerResult<FindAllOrganizationsQuery> {
    let filter = if query.include_deleted {
        ""
    } else {
        ACTIVE_ONLY
    };
    let offset = (query.page - 1) * query.page_size;
    let rows: Vec<OrganizationRow> = database
        .rows(
            &format!(
                r#"SELECT * FROM "organization".organizations {filter}
                   ORDER BY created_at DESC LIMIT $1 OFFSET $2"#
            ),
            &[&query.page_size, &offset],
        )
        .await
        .map_err(translate_database_errors)?;
    let (total,): (i32,) = database
        .row(
            &format!(r#"SELECT COUNT(*)::int AS value FROM "organization".organizations {filter}"#),
            &[],
        )
        .await
        .map_err(translate_database_errors)?;

    Ok(OrganizationsPage {
        organizations: rows.into_iter().map(OrganizationView::from).collect(),
        page: query.page,
        page_size: query.page_size,
        total: i64::from(total),
    })
}
