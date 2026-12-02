use async_trait::async_trait;
use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use crate::subscription::errors::{BillingGatewayUnavailable, InvalidWebhookSignature};
use crate::webhook_event::stripe_webhook_value_object::StripeWebhookEvent;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateCustomerInput {
    pub organization_id: OrganizationId,
    pub email: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateCustomerResult {
    pub stripe_customer_id: String,
}

/// The price is the gateway's concern (configuration), so commands stay gateway-agnostic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CreateSubscriptionInput {
    pub stripe_customer_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubscriptionState {
    pub stripe_subscription_id: String,
    pub status: String,
    pub current_period_end: Option<OffsetDateTime>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelSubscriptionInput {
    pub stripe_subscription_id: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CancelSubscriptionResult {
    pub status: String,
    pub current_period_end: Option<OffsetDateTime>,
}

/// `payload` is the exact body the provider signed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VerifyWebhookInput {
    pub payload: String,
    pub signature: String,
}

/// The billing provider, narrowed to the operations the use cases need.
#[async_trait]
pub trait BillingGateway: Send + Sync + 'static {
    async fn create_customer(
        &self,
        input: CreateCustomerInput,
    ) -> Result<CreateCustomerResult, BillingGatewayUnavailable>;

    async fn create_subscription(
        &self,
        input: CreateSubscriptionInput,
    ) -> Result<SubscriptionState, BillingGatewayUnavailable>;

    async fn cancel_subscription(
        &self,
        input: CancelSubscriptionInput,
    ) -> Result<CancelSubscriptionResult, BillingGatewayUnavailable>;

    async fn verify_and_parse_webhook(
        &self,
        input: VerifyWebhookInput,
    ) -> Result<StripeWebhookEvent, InvalidWebhookSignature>;
}
