use kernel::ddd::{Field, OrganizationId, Spec, Specification};

use super::root::WalletRoot;

pub const ORGANIZATION_ID: Field<WalletRoot, OrganizationId> =
    Field::new("organizationId", |wallet| &wallet.organization_id);

pub fn for_organization(organization_id: OrganizationId) -> Specification<WalletRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}
