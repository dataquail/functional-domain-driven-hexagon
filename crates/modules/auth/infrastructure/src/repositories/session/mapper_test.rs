use database::rows::SessionRow;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::{to_domain, to_persistence};

#[test]
fn a_row_round_trips_revoked_or_not() {
    for revoked_at in [None, Some(OffsetDateTime::UNIX_EPOCH)] {
        let row = SessionRow {
            id: Uuid::from_u128(1),
            user_id: Uuid::from_u128(2),
            subject: "subject-1".to_owned(),
            expires_at: OffsetDateTime::UNIX_EPOCH,
            absolute_expires_at: OffsetDateTime::UNIX_EPOCH,
            revoked_at,
            created_at: OffsetDateTime::UNIX_EPOCH,
            last_used_at: OffsetDateTime::UNIX_EPOCH,
        };

        assert_eq!(to_persistence(&to_domain(row.clone())), row);
    }
}
