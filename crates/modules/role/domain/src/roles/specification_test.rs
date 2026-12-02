use kernel::ddd::{Criteria, Scalar, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::role_value_object::RoleValueObject;
use super::root_ops;
use super::specification::{for_user, has_role};

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

#[test]
fn has_role_returns_false_on_an_empty_aggregate() {
    assert!(!has_role(RoleValueObject::SuperAdmin)(&root_ops::empty(
        user_id()
    )));
}

#[test]
fn has_role_returns_true_after_the_role_is_granted() {
    let granted =
        root_ops::grant(&root_ops::empty(user_id()), RoleValueObject::SuperAdmin).unwrap();
    assert!(has_role(RoleValueObject::SuperAdmin)(&granted.roles));
}

#[test]
fn for_user_carries_an_eq_criteria_over_the_user_id() {
    assert_eq!(
        for_user(user_id()).criteria(),
        &Criteria::Eq {
            field: "userId",
            value: Scalar::Uuid(user_id().into_uuid()),
        }
    );
}
