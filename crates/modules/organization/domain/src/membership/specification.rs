use kernel::ddd::{Field, OrganizationId, Spec, Specification, UserId};

use super::root::MembershipRoot;

pub const USER_ID: Field<MembershipRoot, UserId> =
    Field::new("userId", |membership| &membership.user_id);
pub const ORGANIZATION_ID: Field<MembershipRoot, OrganizationId> =
    Field::new("organizationId", |membership| &membership.organization_id);

/// The composite identity is `Spec::and([for_user(u), for_organization(o)])` at the call site.
pub fn for_user(user_id: UserId) -> Specification<MembershipRoot> {
    Spec::eq(USER_ID, user_id)
}

pub fn for_organization(organization_id: OrganizationId) -> Specification<MembershipRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}
