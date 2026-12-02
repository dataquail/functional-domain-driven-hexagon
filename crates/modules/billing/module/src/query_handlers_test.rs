use billing_application::queries::BillingQueryGroup;
use billing_application::queries::find_subscription_by_organization::query::FindSubscriptionByOrganizationQuery;
use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;

#[test]
fn every_billing_query_can_travel_as_json() {
    let problems = check_serializable::<BillingQueryGroup>()
        .message::<FindSubscriptionByOrganizationQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
