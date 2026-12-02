use database::rows::OrganizationRow;
use kernel::ddd::OrganizationId;
use organization_domain::organization::root::OrganizationRoot;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[("id", "id"), ("deletedAt", "deleted_at")];

pub fn to_domain(row: OrganizationRow) -> OrganizationRoot {
    OrganizationRoot {
        id: OrganizationId::new(row.id),
        name: row.name,
        created_at: row.created_at,
        updated_at: row.updated_at,
        deleted_at: row.deleted_at,
    }
}

pub fn to_persistence(organization: &OrganizationRoot) -> OrganizationRow {
    OrganizationRow {
        id: organization.id.into_uuid(),
        name: organization.name.clone(),
        created_at: organization.created_at,
        updated_at: organization.updated_at,
        deleted_at: organization.deleted_at,
    }
}
