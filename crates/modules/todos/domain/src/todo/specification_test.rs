use kernel::ddd::{Criteria, OrganizationId, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::id::TodoId;
use super::root::TodoRoot;
use super::root_ops::{CreateInput, create};
use super::specification::{for_organization, with_id};

const ALICE: TodoId = TodoId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BOB: TodoId = TodoId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const OTHER_ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn buy_milk() -> TodoRoot {
    create(CreateInput {
        id: ALICE,
        organization_id: ORG,
        title: "Buy milk".to_owned(),
        now: datetime!(2025-01-01 00:00 UTC),
    })
}

#[test]
fn with_id_matches_the_todo_with_the_given_id_and_no_other() {
    assert_eq!(
        [
            with_id(ALICE).is_satisfied_by(&buy_milk()),
            with_id(BOB).is_satisfied_by(&buy_milk()),
        ],
        [true, false]
    );
}

#[test]
fn with_id_carries_an_eq_criteria_over_the_id_column() {
    assert_eq!(
        with_id(ALICE).criteria(),
        &Criteria::Eq {
            field: "id",
            value: Scalar::Uuid(ALICE.into_uuid())
        }
    );
}

#[test]
fn for_organization_matches_the_todo_owned_by_the_given_org_and_no_other() {
    assert_eq!(
        [
            for_organization(ORG).is_satisfied_by(&buy_milk()),
            for_organization(OTHER_ORG).is_satisfied_by(&buy_milk()),
        ],
        [true, false]
    );
}

#[test]
fn for_organization_carries_an_eq_criteria_over_the_organization_id_column() {
    assert_eq!(
        for_organization(ORG).criteria(),
        &Criteria::Eq {
            field: "organizationId",
            value: Scalar::Uuid(ORG.into_uuid())
        }
    );
}
