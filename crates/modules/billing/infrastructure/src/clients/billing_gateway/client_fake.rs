use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use billing_domain::ports::clients::billing_gateway_client::{
    BillingGateway, CancelSubscriptionInput, CancelSubscriptionResult, CreateCustomerInput,
    CreateCustomerResult, CreateSubscriptionInput, SubscriptionState, VerifyWebhookInput,
};
use billing_domain::subscription::errors::{BillingGatewayUnavailable, InvalidWebhookSignature};
use billing_domain::webhook_event::stripe_webhook_value_object::StripeWebhookEvent;
use kernel::ddd::OrganizationId;
use time::{Duration, OffsetDateTime};

/// The one signature the fake accepts; a test delivers a JSON-encoded `StripeWebhookEvent` with it.
pub const FAKE_WEBHOOK_SIGNATURE: &str = "t=fake,v1=fake";

#[derive(Default)]
struct FakeState {
    counter: u64,
    customers: HashMap<OrganizationId, String>,
    subscriptions: HashMap<String, SubscriptionState>,
}

impl FakeState {
    fn next_id(&mut self, prefix: &str) -> String {
        self.counter += 1;
        format!("{prefix}_test_{}", self.counter)
    }
}

/// An in-memory simulator of the provider at the surface billing depends on: idempotent
/// customers per organization, subscriptions that start `active` for 30 days, cancellation.
#[derive(Default)]
pub struct BillingGatewayFake {
    state: Mutex<FakeState>,
}

impl BillingGatewayFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn state(&self) -> MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl BillingGateway for BillingGatewayFake {
    async fn create_customer(
        &self,
        input: CreateCustomerInput,
    ) -> Result<CreateCustomerResult, BillingGatewayUnavailable> {
        let mut state = self.state();
        let stripe_customer_id = match state.customers.get(&input.organization_id) {
            Some(existing) => existing.clone(),
            None => {
                let id = state.next_id("cus");
                state.customers.insert(input.organization_id, id.clone());
                id
            }
        };
        Ok(CreateCustomerResult { stripe_customer_id })
    }

    async fn create_subscription(
        &self,
        _: CreateSubscriptionInput,
    ) -> Result<SubscriptionState, BillingGatewayUnavailable> {
        let mut state = self.state();
        let subscription = SubscriptionState {
            stripe_subscription_id: state.next_id("sub"),
            status: "active".to_owned(),
            current_period_end: Some(OffsetDateTime::now_utc() + Duration::days(30)),
        };
        state.subscriptions.insert(
            subscription.stripe_subscription_id.clone(),
            subscription.clone(),
        );
        Ok(subscription)
    }

    async fn cancel_subscription(
        &self,
        input: CancelSubscriptionInput,
    ) -> Result<CancelSubscriptionResult, BillingGatewayUnavailable> {
        let mut state = self.state();
        let Some(subscription) = state.subscriptions.get_mut(&input.stripe_subscription_id) else {
            return Ok(CancelSubscriptionResult {
                status: "canceled".to_owned(),
                current_period_end: None,
            });
        };
        subscription.status = "canceled".to_owned();
        Ok(CancelSubscriptionResult {
            status: subscription.status.clone(),
            current_period_end: subscription.current_period_end,
        })
    }

    async fn verify_and_parse_webhook(
        &self,
        input: VerifyWebhookInput,
    ) -> Result<StripeWebhookEvent, InvalidWebhookSignature> {
        if input.signature != FAKE_WEBHOOK_SIGNATURE {
            return Err(InvalidWebhookSignature {
                message: "fake gateway: signature mismatch".to_owned(),
            });
        }
        serde_json::from_str(&input.payload).map_err(|error| InvalidWebhookSignature {
            message: format!("fake gateway: payload is not a StripeWebhookEvent: {error}"),
        })
    }
}
