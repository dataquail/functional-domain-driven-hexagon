use kernel::ddd::{Criteria, Scalar, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::root::UserRoot;
use super::root_ops::{CreateInput, create};
use super::specification::{with_email, with_id};

const ALICE: UserId = UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: UserId = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

fn alice() -> UserRoot {
    create(CreateInput {
        id: ALICE,
        email: "alice@example.com".to_owned(),
        address: None,
        now: datetime!(2025-01-01 0:00 UTC),
    })
    .user
}

#[test]
fn with_id_matches_the_user_with_the_given_id_and_no_other() {
    assert!(with_id(ALICE).is_satisfied_by(&alice()));
    assert!(!with_id(BOB).is_satisfied_by(&alice()));
}

#[test]
fn with_id_carries_an_eq_criteria_over_the_id_column() {
    assert_eq!(
        with_id(ALICE).criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Uuid(ALICE.into_uuid()),
        }
    );
}

#[test]
fn with_email_matches_the_user_with_the_given_email_and_no_other() {
    assert!(with_email("alice@example.com").is_satisfied_by(&alice()));
    assert!(!with_email("nobody@example.com").is_satisfied_by(&alice()));
}

#[test]
fn with_email_carries_an_eq_criteria_over_the_email_column() {
    assert_eq!(
        with_email("alice@example.com").criteria(),
        &Criteria::Eq {
            field: "email",
            value: Scalar::Text("alice@example.com".to_owned()),
        }
    );
}
