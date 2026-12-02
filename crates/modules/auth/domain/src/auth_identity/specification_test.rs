use kernel::ddd::{Criteria, Scalar, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::root::AuthIdentityRoot;
use super::specification::by_subject;

fn identity() -> AuthIdentityRoot {
    AuthIdentityRoot {
        subject: "identity-sub-1".to_owned(),
        user_id: UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111)),
        provider: "better-auth".to_owned(),
    }
}

#[test]
fn by_subject_matches_the_identity_with_the_given_subject_and_no_other() {
    assert!(by_subject("identity-sub-1").is_satisfied_by(&identity()));
    assert!(!by_subject("other-sub").is_satisfied_by(&identity()));
}

#[test]
fn by_subject_carries_an_eq_criteria_over_the_subject_column() {
    assert_eq!(
        by_subject("identity-sub-1").criteria(),
        &Criteria::Eq {
            field: "subject",
            value: Scalar::Text("identity-sub-1".to_owned()),
        }
    );
}
