use axum::extract::State;
use billing_application::commands::cancel_subscription::command::{
    CancelSubscriptionCommand, CancelSubscriptionError, CanceledSubscription,
};
use billing_application::policies::policies::BillingResource;
use contracts::billing::{OrgParams, SubscriptionResponse};
use contracts::http_errors::BadGateway;
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::subscription_response_util::{subscription_not_found, subscription_response};

fn to_http(error: CancelSubscriptionError) -> HttpFailure {
    match error {
        CancelSubscriptionError::SubscriptionNotFound(missing) => {
            subscription_not_found(missing.organization_id)
        }
        CancelSubscriptionError::BillingGatewayUnavailable(down) => {
            HttpFailure::declared(&BadGateway::with_message(down.message))
        }
        CancelSubscriptionError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Canceling is `update`-gated like subscribing; the method is the verb.
pub async fn cancel_subscription_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<ApiJson<SubscriptionResponse>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<BillingResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(HttpFailure::from)?;
    let CanceledSubscription(subscription) = command_bus
        .execute(CancelSubscriptionCommand { organization_id })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(subscription_response(
        subscription.id,
        subscription.organization_id,
        subscription.status,
        subscription.current_period_end,
    )))
}
