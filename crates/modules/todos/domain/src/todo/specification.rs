use kernel::ddd::{Field, OrganizationId, Spec, Specification};

use super::id::TodoId;
use super::root::TodoRoot;

pub const ID: Field<TodoRoot, TodoId> = Field::new("id", |todo| &todo.id);
pub const ORGANIZATION_ID: Field<TodoRoot, OrganizationId> =
    Field::new("organizationId", |todo| &todo.organization_id);

/// Every read is org-scoped, so an id lookup is composed beside `for_organization`.
pub fn with_id(id: TodoId) -> Specification<TodoRoot> {
    Spec::eq(ID, id)
}

pub fn for_organization(organization_id: OrganizationId) -> Specification<TodoRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}
