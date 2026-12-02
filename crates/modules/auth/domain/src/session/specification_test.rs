use kernel::ddd::{Criteria, Scalar, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::id::SessionId;
use super::root::SessionRoot;
use super::root_ops::{CreateInput, create};
use super::specification::with_id;

const ID: SessionId = SessionId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_ID: SessionId =
    SessionId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

fn session() -> SessionRoot {
    create(CreateInput {
        id: ID,
        user_id: UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333)),
        subject: "subject-1".to_owned(),
        now: datetime!(2025-01-01 0:00 UTC),
        ttl_seconds: 3600,
        absolute_ttl_seconds: 43200,
    })
}

#[test]
fn with_id_matches_the_session_with_the_given_id_and_no_other() {
    assert!(with_id(ID).is_satisfied_by(&session()));
    assert!(!with_id(OTHER_ID).is_satisfied_by(&session()));
}

#[test]
fn with_id_carries_an_eq_criteria_over_the_id_column() {
    assert_eq!(
        with_id(ID).criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Uuid(ID.into_uuid()),
        }
    );
}
