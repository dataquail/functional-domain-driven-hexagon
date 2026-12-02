use kernel::ddd::{Criteria, OrganizationId, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::id::WalletId;
use super::root::WalletRoot;
use super::root_ops::{CreateInput, create};
use super::specification::for_organization;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));

fn acme_wallet() -> WalletRoot {
    create(CreateInput {
        id: WalletId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa)),
        organization_id: ACME,
        now: datetime!(2025-01-01 0:00 UTC),
    })
    .wallet
}

#[test]
fn for_organization_matches_the_wallet_belonging_to_the_given_organization_and_no_other() {
    assert!(for_organization(ACME).is_satisfied_by(&acme_wallet()));
    assert!(!for_organization(BETA).is_satisfied_by(&acme_wallet()));
}

#[test]
fn for_organization_carries_an_eq_criteria_over_the_organization_id_field() {
    assert_eq!(
        for_organization(ACME).criteria(),
        &Criteria::Eq {
            field: "organizationId",
            value: Scalar::Uuid(ACME.into_uuid()),
        }
    );
}
