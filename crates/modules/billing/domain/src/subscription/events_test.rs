use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{SubscriptionCanceled, SubscriptionStarted, SubscriptionStatusChanged};
use super::id::SubscriptionId;

const SUBSCRIPTION: &str = "aaaaaaaa-aaaa-aaaa-aaaa-aaaaaaaaaaaa";
const ORG: &str = "11111111-1111-1111-1111-111111111111";

fn ids() -> (SubscriptionId, OrganizationId) {
    (
        SubscriptionId::new(Uuid::parse_str(SUBSCRIPTION).unwrap()),
        OrganizationId::new(Uuid::parse_str(ORG).unwrap()),
    )
}

fn round_trips<E>(event: &E, expected: serde_json::Value)
where
    E: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let encoded = serde_json::to_value(event).unwrap();
    assert_eq!(encoded, expected);
    assert_eq!(&serde_json::from_value::<E>(encoded).unwrap(), event);
}

#[test]
fn subscription_events_travel_in_the_ts_payload_shape() {
    let (subscription_id, organization_id) = ids();
    round_trips(
        &SubscriptionStarted {
            subscription_id,
            organization_id,
            stripe_subscription_id: "sub_x".to_owned(),
            status: "active".to_owned(),
        },
        serde_json::json!({
            "_tag": "SubscriptionStarted",
            "subscriptionId": SUBSCRIPTION,
            "organizationId": ORG,
            "stripeSubscriptionId": "sub_x",
            "status": "active",
        }),
    );
    round_trips(
        &SubscriptionStatusChanged {
            subscription_id,
            organization_id,
            status: "past_due".to_owned(),
            previous_status: "active".to_owned(),
        },
        serde_json::json!({
            "_tag": "SubscriptionStatusChanged",
            "subscriptionId": SUBSCRIPTION,
            "organizationId": ORG,
            "status": "past_due",
            "previousStatus": "active",
        }),
    );
    round_trips(
        &SubscriptionCanceled {
            subscription_id,
            organization_id,
        },
        serde_json::json!({
            "_tag": "SubscriptionCanceled",
            "subscriptionId": SUBSCRIPTION,
            "organizationId": ORG,
        }),
    );
}
