use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::id::ApiTokenId;

/// Only the token's hash is kept; the plaintext is shown once, at mint. `expires_at` absent means
/// the token never lapses on time.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiTokenRoot {
    pub id: ApiTokenId,
    pub user_id: UserId,
    pub token_hash: String,
    pub prefix: String,
    pub label: String,
    pub expires_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub last_used_at: OffsetDateTime,
}
