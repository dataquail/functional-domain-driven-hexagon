use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root::{DeviceGrantRoot, DeviceGrantStatus};
use database::rows::DeviceGrantRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[
    ("deviceCodeHash", "device_code_hash"),
    ("userCode", "user_code"),
];

const APPROVED: &str = "approved";
const PENDING: &str = "pending";

/// The column is free text: anything but the approved sentinel reads as pending.
fn to_status(status: &str) -> DeviceGrantStatus {
    if status == APPROVED {
        DeviceGrantStatus::Approved
    } else {
        DeviceGrantStatus::Pending
    }
}

pub fn to_domain(row: DeviceGrantRow) -> DeviceGrantRoot {
    DeviceGrantRoot {
        id: DeviceGrantId::new(row.id),
        device_code_hash: row.device_code_hash,
        user_code: row.user_code,
        status: to_status(&row.status),
        user_id: row.user_id.map(UserId::new),
        created_at: row.created_at,
        expires_at: row.expires_at,
        approved_at: row.approved_at,
    }
}

pub fn to_persistence(grant: &DeviceGrantRoot) -> DeviceGrantRow {
    DeviceGrantRow {
        id: grant.id.into_uuid(),
        device_code_hash: grant.device_code_hash.clone(),
        user_code: grant.user_code.clone(),
        status: match grant.status {
            DeviceGrantStatus::Approved => APPROVED,
            DeviceGrantStatus::Pending => PENDING,
        }
        .to_owned(),
        user_id: grant.user_id.map(UserId::into_uuid),
        created_at: grant.created_at,
        expires_at: grant.expires_at,
        approved_at: grant.approved_at,
    }
}
