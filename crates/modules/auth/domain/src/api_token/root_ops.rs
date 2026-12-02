use kernel::ddd::UserId;
use time::OffsetDateTime;

use super::id::ApiTokenId;
use super::root::ApiTokenRoot;

pub const API_TOKEN_PREFIX: &str = "pat";

pub struct MintInput {
    pub id: ApiTokenId,
    pub user_id: UserId,
    pub token_hash: String,
    pub prefix: String,
    pub label: String,
    pub now: OffsetDateTime,
    pub expires_at: Option<OffsetDateTime>,
}

pub fn mint(input: MintInput) -> ApiTokenRoot {
    ApiTokenRoot {
        id: input.id,
        user_id: input.user_id,
        token_hash: input.token_hash,
        prefix: input.prefix,
        label: input.label,
        expires_at: input.expires_at,
        revoked_at: None,
        created_at: input.now,
        last_used_at: input.now,
    }
}

/// Stamps the last use; the expiry is fixed at mint and never slides.
pub fn touch(token: &ApiTokenRoot, now: OffsetDateTime) -> ApiTokenRoot {
    ApiTokenRoot {
        last_used_at: now,
        ..token.clone()
    }
}

/// The wire format `pat_<publicId>_<secret>`.
pub fn assemble_token(public_id: &str, secret: &str) -> String {
    format!("{API_TOKEN_PREFIX}_{public_id}_{secret}")
}

/// The non-secret leading fragment of a token, shown in listings.
pub fn display_prefix(public_id: &str) -> String {
    format!("{API_TOKEN_PREFIX}_{public_id}")
}
