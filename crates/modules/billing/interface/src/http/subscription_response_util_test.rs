use billing_domain::subscription::id::SubscriptionId;
use contracts::billing::SubscriptionResponse;
use contracts::datetime::DateTimeUtc;
use contracts::ids::{
    OrganizationId as ContractOrganizationId, SubscriptionId as ContractSubscriptionId,
};
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::subscription_response_util::subscription_response;

const ID: Uuid = Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa);
const ORG: Uuid = Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111);

#[test]
fn renders_a_subscription_with_its_period_end_truncated_to_milliseconds() {
    let period_end = time::macros::datetime!(2025-01-01 00:00:00.123456 UTC);

    assert_eq!(
        subscription_response(
            SubscriptionId::new(ID),
            OrganizationId::new(ORG),
            "active".to_owned(),
            Some(period_end),
        ),
        SubscriptionResponse {
            id: ContractSubscriptionId::new(ID),
            organization_id: ContractOrganizationId::new(ORG),
            status: "active".to_owned(),
            current_period_end: Some(DateTimeUtc::new(period_end)),
        }
    );
}

#[test]
fn renders_an_absent_period_end_as_null() {
    let response = subscription_response(
        SubscriptionId::new(ID),
        OrganizationId::new(ORG),
        "incomplete".to_owned(),
        None,
    );

    assert_eq!(
        serde_json::to_value(&response).unwrap()["currentPeriodEnd"],
        serde_json::Value::Null
    );
}
