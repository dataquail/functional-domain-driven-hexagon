use kernel::ddd::{Field, Spec, Specification, UserId};
use time::OffsetDateTime;

use super::id::ApiTokenId;
use super::root::ApiTokenRoot;

pub const ID: Field<ApiTokenRoot, ApiTokenId> = Field::new("id", |token| &token.id);
pub const TOKEN_HASH: Field<ApiTokenRoot, String> =
    Field::new("tokenHash", |token| &token.token_hash);
pub const USER_ID: Field<ApiTokenRoot, UserId> = Field::new("userId", |token| &token.user_id);
pub const REVOKED_AT: Field<ApiTokenRoot, Option<OffsetDateTime>> =
    Field::new("revokedAt", |token| &token.revoked_at);

pub fn with_id(id: ApiTokenId) -> Specification<ApiTokenRoot> {
    Spec::eq(ID, id)
}

pub fn with_hash(token_hash: impl Into<String>) -> Specification<ApiTokenRoot> {
    Spec::eq(TOKEN_HASH, token_hash.into())
}

/// The owner's active tokens.
pub fn for_user(user_id: UserId) -> Specification<ApiTokenRoot> {
    Spec::and([Spec::eq(USER_ID, user_id), Spec::is_null(REVOKED_AT)])
}

pub fn is_expired(token: &ApiTokenRoot, now: OffsetDateTime) -> bool {
    token.expires_at.is_some_and(|expires_at| expires_at <= now)
}
