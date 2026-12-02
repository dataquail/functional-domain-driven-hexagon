use billing_domain::subscription::id::SubscriptionId;
use cqrs::HandlerResult;
use database::rows::SubscriptionRow;
use database::{Database, translate_database_errors};
use kernel::ddd::OrganizationId;

use super::query::{FindSubscriptionByOrganizationQuery, SubscriptionView};

#[tracing::instrument(name = "findSubscriptionByOrganizationHandler", skip_all)]
pub async fn find_subscription_by_organization_handler(
    database: &Database,
    query: FindSubscriptionByOrganizationQuery,
) -> HandlerResult<FindSubscriptionByOrganizationQuery> {
    let row: Option<SubscriptionRow> = database
        .maybe_row(
            "SELECT * FROM billing.subscriptions WHERE organization_id = $1",
            &[&query.organization_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    Ok(row.map(|row| SubscriptionView {
        id: SubscriptionId::new(row.id),
        organization_id: OrganizationId::new(row.organization_id),
        status: row.status,
        current_period_end: row.current_period_end,
    }))
}
