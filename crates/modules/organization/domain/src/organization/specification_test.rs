use kernel::ddd::{Criteria, OrganizationId, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::root_ops::{CreateInput, create, soft_delete};
use super::specification::{is_deleted, not_deleted, with_id};

fn id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn seed() -> super::root::OrganizationRoot {
    create(CreateInput {
        id: id(),
        name: "Acme".to_owned(),
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .organization
}

#[test]
fn returns_false_on_a_fresh_org_and_true_after_soft_delete() {
    let organization = seed();
    assert!(!is_deleted().is_satisfied_by(&organization));
    assert!(not_deleted().is_satisfied_by(&organization));

    let deleted = soft_delete(&organization, datetime!(2026-02-01 00:00 UTC))
        .unwrap()
        .organization;
    assert!(is_deleted().is_satisfied_by(&deleted));
    assert!(!not_deleted().is_satisfied_by(&deleted));
}

#[test]
fn carry_criteria_complementary_over_deleted_at() {
    assert_eq!(
        is_deleted().criteria(),
        &Criteria::IsNotNull { field: "deletedAt" }
    );
    assert_eq!(
        not_deleted().criteria(),
        &Criteria::IsNull { field: "deletedAt" }
    );
}

#[test]
fn matches_only_the_org_with_the_given_id_and_carries_an_eq_criteria() {
    let organization = seed();
    let other = OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

    assert!(with_id(id()).is_satisfied_by(&organization));
    assert!(!with_id(other).is_satisfied_by(&organization));
    assert_eq!(
        with_id(id()).criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Uuid(id().into_uuid())
        }
    );
}
