use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{OrganizationRoleGranted, OrganizationRoleRevoked};
use super::organization_role_value_object::OrganizationRoleValueObject::Admin;

const USER: &str = "11111111-1111-1111-1111-111111111111";
const ORG: &str = "22222222-2222-2222-2222-222222222222";
const ISSUER: &str = "99999999-9999-9999-9999-999999999999";

#[test]
fn organization_role_events_travel_in_the_ts_payload_shape() {
    let granted = OrganizationRoleGranted {
        user_id: UserId::new(Uuid::parse_str(USER).unwrap()),
        organization_id: OrganizationId::new(Uuid::parse_str(ORG).unwrap()),
        role: Admin,
        issued_by: UserId::new(Uuid::parse_str(ISSUER).unwrap()),
    };
    let revoked = OrganizationRoleRevoked {
        user_id: granted.user_id,
        organization_id: granted.organization_id,
        role: Admin,
    };

    assert_eq!(
        serde_json::to_value(&granted).unwrap(),
        serde_json::json!({
            "_tag": "OrganizationRoleGranted", "userId": USER, "organizationId": ORG,
            "role": "admin", "issuedBy": ISSUER,
        })
    );
    assert_eq!(
        serde_json::to_value(&revoked).unwrap(),
        serde_json::json!({
            "_tag": "OrganizationRoleRevoked", "userId": USER, "organizationId": ORG,
            "role": "admin",
        })
    );
    assert_eq!(
        serde_json::from_value::<OrganizationRoleGranted>(serde_json::to_value(&granted).unwrap())
            .unwrap(),
        granted
    );
}
