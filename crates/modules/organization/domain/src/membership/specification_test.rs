use kernel::ddd::{Criteria, OrganizationId, Scalar, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::root::MembershipRoot;
use super::root_ops::{CreateInput, create};
use super::specification::{for_organization, for_user};

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333))
}

fn seed() -> MembershipRoot {
    create(CreateInput {
        user_id: user_id(),
        organization_id: organization_id(),
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .membership
}

#[test]
fn for_user_matches_only_the_given_user_and_carries_an_eq_criteria() {
    let other = UserId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

    assert!(for_user(user_id()).is_satisfied_by(&seed()));
    assert!(!for_user(other).is_satisfied_by(&seed()));
    assert_eq!(
        for_user(user_id()).criteria(),
        &Criteria::Eq {
            field: "userId",
            value: Scalar::Uuid(user_id().into_uuid())
        }
    );
}

#[test]
fn for_organization_matches_only_the_given_organization_and_carries_an_eq_criteria() {
    let other = OrganizationId::new(Uuid::from_u128(0x4444_4444_4444_4444_4444_4444_4444_4444));

    assert!(for_organization(organization_id()).is_satisfied_by(&seed()));
    assert!(!for_organization(other).is_satisfied_by(&seed()));
    assert_eq!(
        for_organization(organization_id()).criteria(),
        &Criteria::Eq {
            field: "organizationId",
            value: Scalar::Uuid(organization_id().into_uuid())
        }
    );
}
