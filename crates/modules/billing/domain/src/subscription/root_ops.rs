use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::events::{SubscriptionCanceled, SubscriptionStarted, SubscriptionStatusChanged};
use super::id::SubscriptionId;
use super::root::SubscriptionRoot;

pub const CANCELED: &str = "canceled";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub subscription: SubscriptionRoot,
    pub events: Vec<E>,
}

pub struct CreateInput {
    pub id: SubscriptionId,
    pub organization_id: OrganizationId,
    pub stripe_customer_id: String,
    pub stripe_subscription_id: String,
    pub status: String,
    pub current_period_end: Option<OffsetDateTime>,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> Outcome<SubscriptionStarted> {
    let subscription = SubscriptionRoot {
        id: input.id,
        organization_id: input.organization_id,
        stripe_customer_id: input.stripe_customer_id,
        stripe_subscription_id: input.stripe_subscription_id,
        status: input.status,
        current_period_end: input.current_period_end,
        created_at: input.now,
        updated_at: input.now,
    };
    let event = SubscriptionStarted {
        subscription_id: subscription.id,
        organization_id: subscription.organization_id,
        stripe_subscription_id: subscription.stripe_subscription_id.clone(),
        status: subscription.status.clone(),
    };
    Outcome {
        subscription,
        events: vec![event],
    }
}

pub struct ApplyStatusInput {
    pub status: String,
    pub current_period_end: Option<OffsetDateTime>,
    pub now: OffsetDateTime,
}

/// Emits even when the status is unchanged: a redelivered status is still a sync.
pub fn apply_status(
    subscription: &SubscriptionRoot,
    input: ApplyStatusInput,
) -> Outcome<SubscriptionStatusChanged> {
    let event = SubscriptionStatusChanged {
        subscription_id: subscription.id,
        organization_id: subscription.organization_id,
        status: input.status.clone(),
        previous_status: subscription.status.clone(),
    };
    Outcome {
        subscription: SubscriptionRoot {
            status: input.status,
            current_period_end: input.current_period_end,
            updated_at: input.now,
            ..subscription.clone()
        },
        events: vec![event],
    }
}

pub fn cancel(
    subscription: &SubscriptionRoot,
    now: OffsetDateTime,
) -> Outcome<SubscriptionCanceled> {
    Outcome {
        subscription: SubscriptionRoot {
            status: CANCELED.to_owned(),
            updated_at: now,
            ..subscription.clone()
        },
        events: vec![SubscriptionCanceled {
            subscription_id: subscription.id,
            organization_id: subscription.organization_id,
        }],
    }
}
