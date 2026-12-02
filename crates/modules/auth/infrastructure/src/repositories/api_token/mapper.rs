use auth_domain::api_token::id::ApiTokenId;
use auth_domain::api_token::root::ApiTokenRoot;
use database::rows::ApiTokenRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[
    ("id", "id"),
    ("tokenHash", "token_hash"),
    ("userId", "user_id"),
    ("revokedAt", "revoked_at"),
];

pub fn to_domain(row: ApiTokenRow) -> ApiTokenRoot {
    ApiTokenRoot {
        id: ApiTokenId::new(row.id),
        user_id: UserId::new(row.user_id),
        token_hash: row.token_hash,
        prefix: row.prefix,
        label: row.label,
        expires_at: row.expires_at,
        revoked_at: row.revoked_at,
        created_at: row.created_at,
        last_used_at: row.last_used_at,
    }
}

pub fn to_persistence(token: &ApiTokenRoot) -> ApiTokenRow {
    ApiTokenRow {
        id: token.id.into_uuid(),
        user_id: token.user_id.into_uuid(),
        token_hash: token.token_hash.clone(),
        prefix: token.prefix.clone(),
        label: token.label.clone(),
        expires_at: token.expires_at,
        revoked_at: token.revoked_at,
        created_at: token.created_at,
        last_used_at: token.last_used_at,
    }
}
