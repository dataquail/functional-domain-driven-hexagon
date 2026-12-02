use database::rows::OrganizationRoleRow;
use kernel::ddd::{OrganizationId, UserId};
use organization_domain::organization_roles::issued_role_value_object::IssuedRoleValueObject;
use organization_domain::organization_roles::organization_role_value_object::OrganizationRoleValueObject;
use organization_domain::organization_roles::root::OrganizationRolesRoot;
use platform_infra::database::ColumnMap;

/// `roles` is a child collection with no scalar column, which is why `has_role` stays a predicate.
pub const COLUMNS: &ColumnMap = &[("userId", "user_id"), ("organizationId", "organization_id")];

/// Reconstitutes one aggregate from the rows fetched for one pair. Zero rows are `None`, and a
/// role string application code never inserts is skipped rather than failing the read.
pub fn to_domain(rows: &[OrganizationRoleRow]) -> Option<OrganizationRolesRoot> {
    let first = rows.first()?;
    Some(OrganizationRolesRoot {
        user_id: UserId::new(first.user_id),
        organization_id: OrganizationId::new(first.organization_id),
        roles: rows
            .iter()
            .filter_map(|row| {
                OrganizationRoleValueObject::parse(&row.role).map(|role| IssuedRoleValueObject {
                    role,
                    issued_by: UserId::new(row.issued_by),
                })
            })
            .collect(),
    })
}
