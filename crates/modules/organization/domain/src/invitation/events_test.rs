use kernel::ddd::{InvitationId, OrganizationId, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::events::{InvitationAccepted, InvitationIssued, InvitationReissued, InvitationRevoked};

const INVITATION: &str = "11111111-1111-1111-1111-111111111111";
const ORG: &str = "22222222-2222-2222-2222-222222222222";
const USER: &str = "33333333-3333-3333-3333-333333333333";

fn round_trips<E>(event: &E, expected: serde_json::Value)
where
    E: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug,
{
    let encoded = serde_json::to_value(event).unwrap();
    assert_eq!(encoded, expected);
    assert_eq!(&serde_json::from_value::<E>(encoded).unwrap(), event);
}

#[test]
fn invitation_events_travel_in_the_ts_payload_shape() {
    let invitation_id = InvitationId::new(Uuid::parse_str(INVITATION).unwrap());
    let organization_id = OrganizationId::new(Uuid::parse_str(ORG).unwrap());
    round_trips(
        &InvitationIssued {
            invitation_id,
            organization_id,
            invitee_email: "a@example.com".to_owned(),
        },
        serde_json::json!({
            "_tag": "InvitationIssued", "invitationId": INVITATION, "organizationId": ORG,
            "inviteeEmail": "a@example.com",
        }),
    );
    round_trips(
        &InvitationAccepted {
            invitation_id,
            organization_id,
            user_id: UserId::new(Uuid::parse_str(USER).unwrap()),
        },
        serde_json::json!({
            "_tag": "InvitationAccepted", "invitationId": INVITATION, "organizationId": ORG,
            "userId": USER,
        }),
    );
    round_trips(
        &InvitationRevoked {
            invitation_id,
            organization_id,
        },
        serde_json::json!({
            "_tag": "InvitationRevoked", "invitationId": INVITATION, "organizationId": ORG,
        }),
    );
    round_trips(
        &InvitationReissued {
            invitation_id,
            organization_id,
            invitee_email: "a@example.com".to_owned(),
        },
        serde_json::json!({
            "_tag": "InvitationReissued", "invitationId": INVITATION, "organizationId": ORG,
            "inviteeEmail": "a@example.com",
        }),
    );
}
