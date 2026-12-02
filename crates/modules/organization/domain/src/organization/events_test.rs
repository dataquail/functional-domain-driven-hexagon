use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{OrganizationCreated, OrganizationRestored, OrganizationSoftDeleted};

const ORG: &str = "11111111-1111-1111-1111-111111111111";

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::parse_str(ORG).unwrap())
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
fn organization_events_travel_in_the_ts_payload_shape() {
    round_trips(
        &OrganizationCreated {
            organization_id: organization_id(),
            name: "Acme".to_owned(),
        },
        serde_json::json!({ "_tag": "OrganizationCreated", "organizationId": ORG, "name": "Acme" }),
    );
    round_trips(
        &OrganizationSoftDeleted {
            organization_id: organization_id(),
        },
        serde_json::json!({ "_tag": "OrganizationSoftDeleted", "organizationId": ORG }),
    );
    round_trips(
        &OrganizationRestored {
            organization_id: organization_id(),
        },
        serde_json::json!({ "_tag": "OrganizationRestored", "organizationId": ORG }),
    );
}
