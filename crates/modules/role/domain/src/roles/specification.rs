use kernel::ddd::{Field, Spec, Specification, UserId};

use super::role_value_object::RoleValueObject;
use super::root::RolesRoot;

pub const USER_ID: Field<RolesRoot, UserId> = Field::new("userId", |roles| &roles.user_id);

/// Translatable: every row of the aggregate carries the user id, so this is the WHERE the
/// repository fetches the row set by.
pub fn for_user(user_id: UserId) -> Specification<RolesRoot> {
    Spec::eq(USER_ID, user_id)
}

/// Evaluation only. It reaches into the `roles` collection, which a `Criteria` cannot express,
/// so it is a plain predicate and can never be handed to a repository.
pub fn has_role(role: RoleValueObject) -> impl Fn(&RolesRoot) -> bool {
    move |aggregate| aggregate.roles.contains(&role)
}
