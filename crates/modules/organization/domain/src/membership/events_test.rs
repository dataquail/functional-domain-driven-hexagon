use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{MembershipCreated, MembershipRevoked};

const USER: &str = "11111111-1111-1111-1111-111111111111";
const ORG: &str = "22222222-2222-2222-2222-222222222222";

#[test]
fn membership_events_travel_in_the_ts_payload_shape() {
    let user_id = UserId::new(Uuid::parse_str(USER).unwrap());
    let organization_id = OrganizationId::new(Uuid::parse_str(ORG).unwrap());
    let created = MembershipCreated {
        user_id,
        organization_id,
    };
    let revoked = MembershipRevoked {
        user_id,
        organization_id,
    };

    assert_eq!(
        serde_json::to_value(&created).unwrap(),
        serde_json::json!({ "_tag": "MembershipCreated", "userId": USER, "organizationId": ORG })
    );
    assert_eq!(
        serde_json::to_value(&revoked).unwrap(),
        serde_json::json!({ "_tag": "MembershipRevoked", "userId": USER, "organizationId": ORG })
    );
    assert_eq!(
        serde_json::from_value::<MembershipCreated>(serde_json::to_value(&created).unwrap())
            .unwrap(),
        created
    );
}
