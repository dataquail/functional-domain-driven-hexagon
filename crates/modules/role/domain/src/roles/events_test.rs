use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{RoleGranted, RoleRevoked};
use super::role_value_object::RoleValueObject;

const USER: &str = "11111111-1111-1111-1111-111111111111";

fn user_id() -> UserId {
    UserId::new(Uuid::parse_str(USER).unwrap())
}

#[test]
fn role_granted_travels_in_the_ts_payload_shape() {
    let event = RoleGranted {
        user_id: user_id(),
        role: RoleValueObject::SuperAdmin,
    };
    let encoded = serde_json::to_value(&event).unwrap();

    assert_eq!(
        encoded,
        serde_json::json!({ "_tag": "RoleGranted", "userId": USER, "role": "super_admin" })
    );
    assert_eq!(
        serde_json::from_value::<RoleGranted>(encoded).unwrap(),
        event
    );
}

#[test]
fn role_revoked_travels_in_the_ts_payload_shape() {
    let event = RoleRevoked {
        user_id: user_id(),
        role: RoleValueObject::SuperAdmin,
    };
    let encoded = serde_json::to_value(&event).unwrap();

    assert_eq!(
        encoded,
        serde_json::json!({ "_tag": "RoleRevoked", "userId": USER, "role": "super_admin" })
    );
    assert_eq!(
        serde_json::from_value::<RoleRevoked>(encoded).unwrap(),
        event
    );
}
