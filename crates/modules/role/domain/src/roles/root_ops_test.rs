use kernel::ddd::UserId;
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::errors::{AlreadyHasRole, DoesNotHaveRole};
use super::events::{RoleGranted, RoleRevoked};
use super::role_value_object::RoleValueObject::SuperAdmin;
use super::root_ops;

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

#[test]
fn empty_constructs_an_aggregate_with_no_roles() {
    let aggregate = root_ops::empty(user_id());

    assert_eq!(aggregate.user_id, user_id());
    assert_eq!(aggregate.roles, vec![]);
}

#[test]
fn grant_adds_the_role_and_emits_role_granted() {
    let outcome = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();

    assert_eq!(outcome.roles.roles, vec![SuperAdmin]);
    assert_eq!(
        outcome.events,
        vec![RoleGranted {
            user_id: user_id(),
            role: SuperAdmin
        }]
    );
}

#[test]
fn grant_fails_already_has_role_when_the_role_is_already_held() {
    let first = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();

    assert_eq!(
        root_ops::grant(&first.roles, SuperAdmin),
        Err(AlreadyHasRole {
            user_id: user_id(),
            role: SuperAdmin
        })
    );
}

#[test]
fn revoke_removes_the_role_and_emits_role_revoked() {
    let granted = root_ops::grant(&root_ops::empty(user_id()), SuperAdmin).unwrap();
    let outcome = root_ops::revoke(&granted.roles, SuperAdmin).unwrap();

    assert_eq!(outcome.roles.roles, vec![]);
    assert_eq!(
        outcome.events,
        vec![RoleRevoked {
            user_id: user_id(),
            role: SuperAdmin
        }]
    );
}

#[test]
fn revoke_fails_does_not_have_role_when_the_role_is_not_held() {
    assert_eq!(
        root_ops::revoke(&root_ops::empty(user_id()), SuperAdmin),
        Err(DoesNotHaveRole {
            user_id: user_id(),
            role: SuperAdmin
        })
    );
}
