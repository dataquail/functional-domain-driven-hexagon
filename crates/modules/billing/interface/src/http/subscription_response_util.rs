use billing_domain::subscription::id::SubscriptionId;
use contracts::billing::{SubscriptionNotFoundError, SubscriptionResponse};
use contracts::datetime::DateTimeUtc;
use contracts::ids::{
    OrganizationId as ContractOrganizationId, SubscriptionId as ContractSubscriptionId,
};
use kernel::ddd::OrganizationId;
use platform_infra::http::HttpFailure;

/// The wire view of a subscription, as every endpoint of the group answers it.
pub fn subscription_response(
    id: SubscriptionId,
    organization_id: OrganizationId,
    status: String,
    current_period_end: Option<time::OffsetDateTime>,
) -> SubscriptionResponse {
    SubscriptionResponse {
        id: ContractSubscriptionId::new(id.into_uuid()),
        organization_id: ContractOrganizationId::new(organization_id.into_uuid()),
        status,
        current_period_end: current_period_end.map(DateTimeUtc::new),
    }
}

/// The contract's 404, as the get and cancel endpoints word it.
pub fn subscription_not_found(organization_id: OrganizationId) -> HttpFailure {
    HttpFailure::declared(&SubscriptionNotFoundError {
        organization_id: ContractOrganizationId::new(organization_id.into_uuid()),
        message: format!("No subscription found for organization {organization_id}"),
    })
}
