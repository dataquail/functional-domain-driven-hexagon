use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::errors::{AlreadyHasOrganizationRole, DoesNotHaveOrganizationRole};
use super::events::{OrganizationRoleGranted, OrganizationRoleRevoked};
use super::issued_role_value_object::IssuedRoleValueObject;
use super::organization_role_value_object::OrganizationRoleValueObject::Admin;
use super::root_ops::{empty, grant_role, revoke_role};

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn org_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

fn issued_by() -> UserId {
    UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999))
}

#[test]
fn empty_constructs_an_aggregate_with_no_roles() {
    let aggregate = empty(user_id(), org_id());

    assert_eq!(aggregate.user_id, user_id());
    assert_eq!(aggregate.organization_id, org_id());
    assert_eq!(aggregate.roles, vec![]);
}

#[test]
fn grant_role_adds_the_role_and_emits_organization_role_granted_carrying_issued_by() {
    let outcome = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    assert_eq!(
        outcome.organization_roles.roles,
        vec![IssuedRoleValueObject {
            role: Admin,
            issued_by: issued_by()
        }]
    );
    assert_eq!(
        outcome.events,
        vec![OrganizationRoleGranted {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin,
            issued_by: issued_by()
        }]
    );
}

#[test]
fn grant_role_fails_already_has_organization_role_when_the_role_is_already_held() {
    let first = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    assert_eq!(
        grant_role(&first.organization_roles, Admin, issued_by()),
        Err(AlreadyHasOrganizationRole {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        })
    );
}

#[test]
fn revoke_role_removes_the_role_and_emits_organization_role_revoked() {
    let granted = grant_role(&empty(user_id(), org_id()), Admin, issued_by()).unwrap();

    let outcome = revoke_role(&granted.organization_roles, Admin).unwrap();

    assert_eq!(outcome.organization_roles.roles, vec![]);
    assert_eq!(
        outcome.events,
        vec![OrganizationRoleRevoked {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        }]
    );
}

#[test]
fn revoke_role_fails_does_not_have_organization_role_when_the_role_isnt_held() {
    assert_eq!(
        revoke_role(&empty(user_id(), org_id()), Admin),
        Err(DoesNotHaveOrganizationRole {
            user_id: user_id(),
            organization_id: org_id(),
            role: Admin
        })
    );
}
