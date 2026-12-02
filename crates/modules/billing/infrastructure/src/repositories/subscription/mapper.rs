use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root::SubscriptionRoot;
use database::rows::SubscriptionRow;
use kernel::ddd::OrganizationId;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[
    ("organizationId", "organization_id"),
    ("stripeSubscriptionId", "stripe_subscription_id"),
];

pub fn to_domain(row: SubscriptionRow) -> SubscriptionRoot {
    SubscriptionRoot {
        id: SubscriptionId::new(row.id),
        organization_id: OrganizationId::new(row.organization_id),
        stripe_customer_id: row.stripe_customer_id,
        stripe_subscription_id: row.stripe_subscription_id,
        status: row.status,
        current_period_end: row.current_period_end,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub fn to_persistence(subscription: &SubscriptionRoot) -> SubscriptionRow {
    SubscriptionRow {
        id: subscription.id.into_uuid(),
        organization_id: subscription.organization_id.into_uuid(),
        stripe_customer_id: subscription.stripe_customer_id.clone(),
        stripe_subscription_id: subscription.stripe_subscription_id.clone(),
        status: subscription.status.clone(),
        current_period_end: subscription.current_period_end,
        created_at: subscription.created_at,
        updated_at: subscription.updated_at,
    }
}
