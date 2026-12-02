use axum::extract::State;
use billing_application::policies::policies::BillingResource;
use billing_application::queries::find_subscription_by_organization::query::FindSubscriptionByOrganizationQuery;
use contracts::billing::{OrgParams, SubscriptionResponse};
use cqrs::QueryBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Path};

use crate::http::subscription_response_util::{subscription_not_found, subscription_response};

/// Every member of the organization may see its subscription; only changing it takes an admin.
pub async fn get_current_subscription_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<SubscriptionResponse>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<BillingResource>(&caller, Action::Read, &organization_id)
        .await
        .map_err(HttpFailure::from)?;
    let subscription = query_bus
        .execute(FindSubscriptionByOrganizationQuery { organization_id })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, HttpFailure::from))?
        .ok_or_else(|| subscription_not_found(organization_id))?;
    Ok(ApiJson(subscription_response(
        subscription.id,
        subscription.organization_id,
        subscription.status,
        subscription.current_period_end,
    )))
}
