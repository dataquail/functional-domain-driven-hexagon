use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct PlatformRoleRow {
    pub user_id: Uuid,
    pub role: String,
    pub granted_at: OffsetDateTime,
}

crate::impl_from_row!(PlatformRoleRow {
    user_id,
    role,
    granted_at
});

#[derive(Clone, Debug, PartialEq)]
pub struct EventOutboxRow {
    pub event_id: Uuid,
    pub handler: String,
    pub tag: String,
    pub payload: serde_json::Value,
    pub occurred_at: OffsetDateTime,
    pub relayed_at: Option<OffsetDateTime>,
    pub attempts: i32,
    pub last_attempted_at: Option<OffsetDateTime>,
}

crate::impl_from_row!(EventOutboxRow {
    event_id,
    handler,
    tag,
    payload,
    occurred_at,
    relayed_at,
    attempts,
    last_attempted_at,
});
