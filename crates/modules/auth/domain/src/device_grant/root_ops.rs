use kernel::ddd::UserId;
use time::{Duration, OffsetDateTime};

use super::errors::UserCodeEntropyExhausted;
use super::id::DeviceGrantId;
use super::root::{DeviceGrantRoot, DeviceGrantStatus};

pub const USER_CODE_ALPHABET: &str = "ABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const USER_CODE_LENGTH: usize = 8;

pub struct StartInput {
    pub id: DeviceGrantId,
    pub device_code_hash: String,
    pub user_code: String,
    pub now: OffsetDateTime,
    pub ttl_seconds: i64,
}

pub fn start(input: StartInput) -> DeviceGrantRoot {
    DeviceGrantRoot {
        id: input.id,
        device_code_hash: input.device_code_hash,
        user_code: input.user_code,
        status: DeviceGrantStatus::Pending,
        user_id: None,
        created_at: input.now,
        expires_at: input
            .now
            .saturating_add(Duration::seconds(input.ttl_seconds)),
        approved_at: None,
    }
}

pub fn approve(grant: &DeviceGrantRoot, user_id: UserId, now: OffsetDateTime) -> DeviceGrantRoot {
    DeviceGrantRoot {
        status: DeviceGrantStatus::Approved,
        user_id: Some(user_id),
        approved_at: Some(now),
        ..grant.clone()
    }
}

/// Eight characters from a confusable-free alphabet, shown as `XXXX-XXXX`. Bytes at or above the
/// largest multiple of the alphabet's size are skipped so the modulo stays unbiased.
pub fn to_user_code(bytes: &[u8]) -> Result<String, UserCodeEntropyExhausted> {
    let alphabet = USER_CODE_ALPHABET.as_bytes();
    let size = alphabet.len();
    let limit = 256 - (256 % size);
    let chars: Vec<char> = bytes
        .iter()
        .map(|&byte| usize::from(byte))
        .filter(|&byte| byte < limit)
        .filter_map(|byte| alphabet.get(byte % size).copied().map(char::from))
        .take(USER_CODE_LENGTH)
        .collect();
    match chars.split_at_checked(USER_CODE_LENGTH / 2) {
        Some((head, tail)) if chars.len() == USER_CODE_LENGTH => Ok(format!(
            "{}-{}",
            head.iter().collect::<String>(),
            tail.iter().collect::<String>()
        )),
        _ => Err(UserCodeEntropyExhausted {}),
    }
}
