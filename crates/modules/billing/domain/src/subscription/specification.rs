use kernel::ddd::{Field, OrganizationId, Spec, Specification};

use super::root::SubscriptionRoot;

pub const ORGANIZATION_ID: Field<SubscriptionRoot, OrganizationId> =
    Field::new("organizationId", |subscription| {
        &subscription.organization_id
    });
pub const STRIPE_SUBSCRIPTION_ID: Field<SubscriptionRoot, String> =
    Field::new("stripeSubscriptionId", |subscription| {
        &subscription.stripe_subscription_id
    });

pub fn for_organization(organization_id: OrganizationId) -> Specification<SubscriptionRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}

pub fn with_stripe_subscription_id(
    stripe_subscription_id: impl Into<String>,
) -> Specification<SubscriptionRoot> {
    Spec::eq(STRIPE_SUBSCRIPTION_ID, stripe_subscription_id.into())
}
