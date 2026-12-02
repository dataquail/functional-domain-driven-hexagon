pub mod find_subscription_by_organization;

cqrs::query_group! {
    pub struct BillingQueryGroup;
    pub struct BillingQueryHandlers {
        find_subscription_by_organization: find_subscription_by_organization::query::FindSubscriptionByOrganizationQuery,
    }
}
