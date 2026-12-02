use auth_domain::device_grant::root::DeviceGrantStatus;
use database::rows::DeviceGrantRow;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::{to_domain, to_persistence};

fn row(status: &str, user_id: Option<Uuid>) -> DeviceGrantRow {
    DeviceGrantRow {
        id: Uuid::from_u128(1),
        device_code_hash: "dc-hash".to_owned(),
        user_code: "ABCD-2345".to_owned(),
        status: status.to_owned(),
        user_id,
        created_at: OffsetDateTime::UNIX_EPOCH,
        expires_at: OffsetDateTime::UNIX_EPOCH,
        approved_at: None,
    }
}

#[test]
fn pending_and_approved_rows_round_trip() {
    for seed in [
        row("pending", None),
        row("approved", Some(Uuid::from_u128(2))),
    ] {
        assert_eq!(to_persistence(&to_domain(seed.clone())), seed);
    }
}

#[test]
fn a_status_other_than_approved_reads_as_pending() {
    assert_eq!(
        to_domain(row("bogus", None)).status,
        DeviceGrantStatus::Pending
    );
}
