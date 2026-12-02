use pretty_assertions::assert_eq;

use crate::ddd::{OrganizationId, UserId};

#[test]
fn an_id_is_a_plain_hyphenated_string_on_the_wire() {
    let id: UserId = "00000000-0000-0000-0000-000000000001".parse().unwrap();
    assert_eq!(
        serde_json::to_string(&id).ok(),
        Some("\"00000000-0000-0000-0000-000000000001\"".to_owned())
    );
    assert_eq!(id.to_string(), "00000000-0000-0000-0000-000000000001");
}

#[test]
fn a_non_uuid_does_not_parse() {
    assert!("not-a-uuid".parse::<OrganizationId>().is_err());
}
