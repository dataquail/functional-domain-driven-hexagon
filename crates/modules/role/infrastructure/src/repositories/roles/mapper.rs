use database::rows::PlatformRoleRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;
use role_domain::roles::role_value_object::RoleValueObject;
use role_domain::roles::root::RolesRoot;

/// Only `userId` is filterable: `roles` is a child collection with no scalar column, which is why
/// `has_role` stays a predicate and never reaches this map.
pub const COLUMNS: &ColumnMap = &[("userId", "user_id")];

/// Reconstitutes one aggregate from the rows fetched for a single user. Zero rows are `None`, and
/// a role string application code never inserts is skipped rather than failing the read.
pub fn to_domain(rows: &[PlatformRoleRow]) -> Option<RolesRoot> {
    let first = rows.first()?;
    Some(RolesRoot {
        user_id: UserId::new(first.user_id),
        roles: rows
            .iter()
            .filter_map(|row| RoleValueObject::parse(&row.role))
            .collect(),
    })
}

pub fn role_names(roles: &RolesRoot) -> Vec<&'static str> {
    roles.roles.iter().map(|role| role.as_str()).collect()
}
