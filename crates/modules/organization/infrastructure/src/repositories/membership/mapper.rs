use database::rows::MembershipRow;
use kernel::ddd::{OrganizationId, UserId};
use organization_domain::membership::root::MembershipRoot;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[("userId", "user_id"), ("organizationId", "organization_id")];

pub fn to_domain(row: MembershipRow) -> MembershipRoot {
    MembershipRoot {
        user_id: UserId::new(row.user_id),
        organization_id: OrganizationId::new(row.organization_id),
        created_at: row.created_at,
    }
}

pub fn to_persistence(membership: &MembershipRoot) -> MembershipRow {
    MembershipRow {
        user_id: membership.user_id.into_uuid(),
        organization_id: membership.organization_id.into_uuid(),
        created_at: membership.created_at,
    }
}
