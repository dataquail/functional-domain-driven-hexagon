use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{UserAddressUpdated, UserCreated, UserDeleted};
use super::value_objects::address_value_object::AddressValueObject;

const USER: &str = "11111111-1111-1111-1111-111111111111";

fn user_id() -> UserId {
    UserId::new(Uuid::parse_str(USER).unwrap())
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
fn user_created_carries_its_address_or_null() {
    round_trips(
        &UserCreated {
            user_id: user_id(),
            email: "alice@example.com".to_owned(),
            address: Some(AddressValueObject::new("USA", "123 Main St", "12345").unwrap()),
        },
        serde_json::json!({
            "_tag": "UserCreated", "userId": USER, "email": "alice@example.com",
            "address": { "country": "USA", "street": "123 Main St", "postalCode": "12345" },
        }),
    );
    round_trips(
        &UserCreated {
            user_id: user_id(),
            email: "jit@example.com".to_owned(),
            address: None,
        },
        serde_json::json!({
            "_tag": "UserCreated", "userId": USER, "email": "jit@example.com", "address": null,
        }),
    );
}

#[test]
fn user_deleted_and_user_address_updated_travel_in_the_ts_payload_shape() {
    round_trips(
        &UserDeleted { user_id: user_id() },
        serde_json::json!({ "_tag": "UserDeleted", "userId": USER }),
    );
    round_trips(
        &UserAddressUpdated {
            user_id: user_id(),
            country: "Canada".to_owned(),
            street: "456 Maple Ave".to_owned(),
            postal_code: "K1A0B1".to_owned(),
        },
        serde_json::json!({
            "_tag": "UserAddressUpdated", "userId": USER, "country": "Canada",
            "street": "456 Maple Ave", "postalCode": "K1A0B1",
        }),
    );
}
