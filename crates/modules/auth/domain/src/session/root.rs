use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::id::SessionId;

/// A browser session: `expires_at` slides on use, never past `absolute_expires_at`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRoot {
    pub id: SessionId,
    pub user_id: UserId,
    pub subject: String,
    pub expires_at: OffsetDateTime,
    pub absolute_expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub last_used_at: OffsetDateTime,
}
