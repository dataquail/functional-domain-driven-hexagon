use kernel::ddd::{Field, OrganizationId, Spec, Specification};
use time::OffsetDateTime;

use super::root::OrganizationRoot;

pub const ID: Field<OrganizationRoot, OrganizationId> = Field::new("id", |org| &org.id);
pub const DELETED_AT: Field<OrganizationRoot, Option<OffsetDateTime>> =
    Field::new("deletedAt", |org| &org.deleted_at);

pub fn with_id(id: OrganizationId) -> Specification<OrganizationRoot> {
    Spec::eq(ID, id)
}

/// Doubles as the guard `soft_delete` and `restore` check.
pub fn is_deleted() -> Specification<OrganizationRoot> {
    Spec::is_not_null(DELETED_AT)
}

/// The active-only filter, composed beside `with_id` by every flow but restore.
pub fn not_deleted() -> Specification<OrganizationRoot> {
    Spec::is_null(DELETED_AT)
}
