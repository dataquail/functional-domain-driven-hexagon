use kernel::ddd::UserId;
use time::{Duration, OffsetDateTime};

use super::id::SessionId;
use super::root::SessionRoot;

pub struct CreateInput {
    pub id: SessionId,
    pub user_id: UserId,
    pub subject: String,
    pub now: OffsetDateTime,
    pub ttl_seconds: i64,
    pub absolute_ttl_seconds: i64,
}

pub fn create(input: CreateInput) -> SessionRoot {
    SessionRoot {
        id: input.id,
        user_id: input.user_id,
        subject: input.subject,
        expires_at: input
            .now
            .saturating_add(Duration::seconds(input.ttl_seconds)),
        absolute_expires_at: input
            .now
            .saturating_add(Duration::seconds(input.absolute_ttl_seconds)),
        revoked_at: None,
        created_at: input.now,
        last_used_at: input.now,
    }
}

/// Slides the expiry to `now + ttl_seconds`, clamped to the absolute cap.
pub fn touch(session: &SessionRoot, now: OffsetDateTime, ttl_seconds: i64) -> SessionRoot {
    let candidate = now.saturating_add(Duration::seconds(ttl_seconds));
    SessionRoot {
        expires_at: candidate.min(session.absolute_expires_at),
        last_used_at: now,
        ..session.clone()
    }
}
