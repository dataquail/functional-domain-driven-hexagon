use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct AuthIdentityRow {
    pub subject: String,
    pub user_id: Uuid,
    pub provider: String,
    pub created_at: OffsetDateTime,
}

crate::impl_from_row!(AuthIdentityRow {
    subject,
    user_id,
    provider,
    created_at
});

#[derive(Clone, Debug, PartialEq)]
pub struct SessionRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub subject: String,
    pub expires_at: OffsetDateTime,
    pub absolute_expires_at: OffsetDateTime,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub last_used_at: OffsetDateTime,
}

crate::impl_from_row!(SessionRow {
    id,
    user_id,
    subject,
    expires_at,
    absolute_expires_at,
    revoked_at,
    created_at,
    last_used_at,
});

#[derive(Clone, Debug, PartialEq)]
pub struct ApiTokenRow {
    pub id: Uuid,
    pub user_id: Uuid,
    pub token_hash: String,
    pub prefix: String,
    pub label: String,
    pub expires_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
    pub last_used_at: OffsetDateTime,
}

crate::impl_from_row!(ApiTokenRow {
    id,
    user_id,
    token_hash,
    prefix,
    label,
    expires_at,
    revoked_at,
    created_at,
    last_used_at,
});

#[derive(Clone, Debug, PartialEq)]
pub struct DeviceGrantRow {
    pub id: Uuid,
    pub device_code_hash: String,
    pub user_code: String,
    pub status: String,
    pub user_id: Option<Uuid>,
    pub created_at: OffsetDateTime,
    pub expires_at: OffsetDateTime,
    pub approved_at: Option<OffsetDateTime>,
}

crate::impl_from_row!(DeviceGrantRow {
    id,
    device_code_hash,
    user_code,
    status,
    user_id,
    created_at,
    expires_at,
    approved_at,
});
