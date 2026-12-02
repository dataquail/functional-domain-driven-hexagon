use kernel::ddd::{Criteria, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use time::{Duration, OffsetDateTime};
use uuid::Uuid;

use super::id::DeviceGrantId;
use super::root::DeviceGrantRoot;
use super::root_ops::{StartInput, start};
use super::specification::{is_expired, with_code_hash, with_user_code};

const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);

fn started() -> DeviceGrantRoot {
    start(StartInput {
        id: DeviceGrantId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111)),
        device_code_hash: "hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        now: NOW,
        ttl_seconds: 600,
    })
}

#[test]
fn with_code_hash_matches_the_grant_with_the_given_device_code_hash_and_no_other() {
    assert!(with_code_hash("hash").is_satisfied_by(&started()));
    assert!(!with_code_hash("other").is_satisfied_by(&started()));
}

#[test]
fn with_code_hash_carries_an_eq_criteria_over_the_device_code_hash_column() {
    assert_eq!(
        with_code_hash("hash").criteria(),
        &Criteria::Eq {
            field: "deviceCodeHash",
            value: Scalar::Text("hash".to_owned()),
        }
    );
}

#[test]
fn with_user_code_matches_the_grant_with_the_given_user_code_and_no_other() {
    assert!(with_user_code("ABCD-2345").is_satisfied_by(&started()));
    assert!(!with_user_code("ZZZZ-9999").is_satisfied_by(&started()));
}

#[test]
fn with_user_code_carries_an_eq_criteria_over_the_user_code_column() {
    assert_eq!(
        with_user_code("ABCD-2345").criteria(),
        &Criteria::Eq {
            field: "userCode",
            value: Scalar::Text("ABCD-2345".to_owned()),
        }
    );
}

#[test]
fn is_expired_is_false_before_expiry_and_true_at_after_it() {
    let grant = started();

    assert!(!is_expired(&grant, NOW));
    assert!(is_expired(&grant, grant.expires_at));
    assert!(is_expired(&grant, grant.expires_at + Duration::seconds(1)));
}
