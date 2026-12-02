use kernel::ddd::{Field, OrganizationId, Spec, Specification, UserId};

use super::organization_role_value_object::OrganizationRoleValueObject;
use super::root::OrganizationRolesRoot;

pub const USER_ID: Field<OrganizationRolesRoot, UserId> =
    Field::new("userId", |roles| &roles.user_id);
pub const ORGANIZATION_ID: Field<OrganizationRolesRoot, OrganizationId> =
    Field::new("organizationId", |roles| &roles.organization_id);

/// Every row of the aggregate carries the pair, so `and([for_user, for_organization])` is the
/// WHERE the repository fetches the row set by.
pub fn for_user(user_id: UserId) -> Specification<OrganizationRolesRoot> {
    Spec::eq(USER_ID, user_id)
}

pub fn for_organization(organization_id: OrganizationId) -> Specification<OrganizationRolesRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}

/// Evaluation only. It reaches into the `roles` collection, which a `Criteria` cannot express,
/// so it is a plain predicate and can never be handed to a repository.
pub fn has_role(role: OrganizationRoleValueObject) -> impl Fn(&OrganizationRolesRoot) -> bool {
    move |aggregate| aggregate.roles.iter().any(|issued| issued.role == role)
}
