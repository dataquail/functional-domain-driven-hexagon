use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::id::DeviceGrantId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeviceGrantStatus {
    Pending,
    Approved,
}

/// An RFC 8628 device authorization: only the device code's hash is kept; the user code is what
/// the person types in the browser.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceGrantRoot {
    pub id: DeviceGrantId,
    pub device_code_hash: String,
    pub user_code: String,
    pub status: DeviceGrantStatus,
    pub user_id: Option<UserId>,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub approved_at: Option<OffsetDateTime>,
}
