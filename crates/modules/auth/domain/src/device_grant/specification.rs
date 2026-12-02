use kernel::ddd::{Field, Spec, Specification};
use time::OffsetDateTime;

use super::root::DeviceGrantRoot;

pub const DEVICE_CODE_HASH: Field<DeviceGrantRoot, String> =
    Field::new("deviceCodeHash", |grant| &grant.device_code_hash);
pub const USER_CODE: Field<DeviceGrantRoot, String> =
    Field::new("userCode", |grant| &grant.user_code);

pub fn with_code_hash(device_code_hash: impl Into<String>) -> Specification<DeviceGrantRoot> {
    Spec::eq(DEVICE_CODE_HASH, device_code_hash.into())
}

pub fn with_user_code(user_code: impl Into<String>) -> Specification<DeviceGrantRoot> {
    Spec::eq(USER_CODE, user_code.into())
}

pub fn is_expired(grant: &DeviceGrantRoot, now: OffsetDateTime) -> bool {
    grant.expires_at <= now
}
