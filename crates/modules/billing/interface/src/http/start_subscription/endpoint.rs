use axum::extract::State;
use billing_application::commands::start_subscription::command::{
    StartSubscriptionCommand, StartSubscriptionError, StartedSubscription,
};
use billing_application::policies::policies::BillingResource;
use contracts::billing::{
    OrgParams, StartSubscriptionPayload, SubscriptionAlreadyExistsError, SubscriptionResponse,
};
use contracts::http_errors::BadGateway;
use contracts::ids::OrganizationId as ContractOrganizationId;
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Path, Payload, recover_persistence_unavailable};

use crate::http::subscription_response_util::subscription_response;

fn to_http(error: StartSubscriptionError) -> HttpFailure {
    match error {
        StartSubscriptionError::SubscriptionAlreadyExistsForOrganization(existing) => {
            HttpFailure::declared(&SubscriptionAlreadyExistsError {
                organization_id: ContractOrganizationId::new(existing.organization_id.into_uuid()),
                message: format!(
                    "An active subscription already exists for organization {}",
                    existing.organization_id
                ),
            })
        }
        StartSubscriptionError::BillingGatewayUnavailable(down) => {
            HttpFailure::declared(&BadGateway::with_message(down.message))
        }
        StartSubscriptionError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Subscribing is an `update` of the organization's billing: its admins and super-admins.
pub async fn start_subscription_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
    Payload(_): Payload<StartSubscriptionPayload>,
) -> Result<ApiJson<SubscriptionResponse>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<BillingResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(HttpFailure::from)?;
    let StartedSubscription(subscription) = command_bus
        .execute(StartSubscriptionCommand { organization_id })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(subscription_response(
        subscription.id,
        subscription.organization_id,
        subscription.status,
        subscription.current_period_end,
    )))
}
