use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("SubscriptionNotFound: {organization_id}")]
pub struct SubscriptionNotFound {
    pub organization_id: OrganizationId,
}

impl SubscriptionNotFound {
    pub const TAG: &'static str = "SubscriptionNotFound";
}

/// An organization holds at most one subscription.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("SubscriptionAlreadyExistsForOrganization: {organization_id}")]
pub struct SubscriptionAlreadyExistsForOrganization {
    pub organization_id: OrganizationId,
}

impl SubscriptionAlreadyExistsForOrganization {
    pub const TAG: &'static str = "SubscriptionAlreadyExistsForOrganization";
}

/// The billing provider could not be reached or refused the request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("BillingGatewayUnavailable: {message}")]
pub struct BillingGatewayUnavailable {
    pub message: String,
}

impl BillingGatewayUnavailable {
    pub const TAG: &'static str = "BillingGatewayUnavailable";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("InvalidWebhookSignature: {message}")]
pub struct InvalidWebhookSignature {
    pub message: String,
}

impl InvalidWebhookSignature {
    pub const TAG: &'static str = "InvalidWebhookSignature";
}

/// What `insert_one` may fail with.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InsertSubscriptionError {
    #[error(transparent)]
    SubscriptionAlreadyExistsForOrganization(SubscriptionAlreadyExistsForOrganization),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<SubscriptionAlreadyExistsForOrganization> for InsertSubscriptionError {
    fn from(error: SubscriptionAlreadyExistsForOrganization) -> Self {
        Self::SubscriptionAlreadyExistsForOrganization(error)
    }
}

impl From<PersistenceUnavailable> for InsertSubscriptionError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
