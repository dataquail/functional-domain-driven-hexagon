use database::rows::ApiTokenRow;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::{to_domain, to_persistence};

fn row(expires_at: Option<OffsetDateTime>) -> ApiTokenRow {
    ApiTokenRow {
        id: Uuid::from_u128(1),
        user_id: Uuid::from_u128(2),
        token_hash: "hash".to_owned(),
        prefix: "pat_abcd1234".to_owned(),
        label: "ci".to_owned(),
        expires_at,
        revoked_at: None,
        created_at: OffsetDateTime::UNIX_EPOCH,
        last_used_at: OffsetDateTime::UNIX_EPOCH,
    }
}

#[test]
fn a_row_round_trips_with_and_without_an_expiry() {
    for expires_at in [None, Some(OffsetDateTime::UNIX_EPOCH)] {
        assert_eq!(to_persistence(&to_domain(row(expires_at))), row(expires_at));
    }
}
