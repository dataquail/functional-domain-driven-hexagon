use kernel::ddd::{Criteria, OrganizationId, Scalar, Spec, UserId};
use pretty_assertions::assert_eq;
use uuid::Uuid;

use super::organization_role_value_object::OrganizationRoleValueObject::Admin;
use super::root_ops::{empty, grant_role};
use super::specification::{for_organization, for_user, has_role};

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn org_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

#[test]
fn has_role_returns_false_on_an_empty_aggregate() {
    assert!(!has_role(Admin)(&empty(user_id(), org_id())));
}

#[test]
fn has_role_returns_true_once_the_role_is_granted() {
    let issued_by = UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));
    let granted = grant_role(&empty(user_id(), org_id()), Admin, issued_by).unwrap();

    assert!(has_role(Admin)(&granted.organization_roles));
}

#[test]
fn the_identity_specs_carry_eq_criteria_over_the_pair() {
    assert_eq!(
        Spec::and([for_user(user_id()), for_organization(org_id())]).criteria(),
        &Criteria::And(vec![
            Criteria::Eq {
                field: "userId",
                value: Scalar::Uuid(user_id().into_uuid())
            },
            Criteria::Eq {
                field: "organizationId",
                value: Scalar::Uuid(org_id().into_uuid())
            },
        ])
    );
}
