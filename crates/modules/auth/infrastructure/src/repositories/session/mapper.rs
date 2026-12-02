use auth_domain::session::id::SessionId;
use auth_domain::session::root::SessionRoot;
use database::rows::SessionRow;
use kernel::ddd::UserId;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[("id", "id")];

pub fn to_domain(row: SessionRow) -> SessionRoot {
    SessionRoot {
        id: SessionId::new(row.id),
        user_id: UserId::new(row.user_id),
        subject: row.subject,
        expires_at: row.expires_at,
        absolute_expires_at: row.absolute_expires_at,
        revoked_at: row.revoked_at,
        created_at: row.created_at,
        last_used_at: row.last_used_at,
    }
}

pub fn to_persistence(session: &SessionRoot) -> SessionRow {
    SessionRow {
        id: session.id.into_uuid(),
        user_id: session.user_id.into_uuid(),
        subject: session.subject.clone(),
        expires_at: session.expires_at,
        absolute_expires_at: session.absolute_expires_at,
        revoked_at: session.revoked_at,
        created_at: session.created_at,
        last_used_at: session.last_used_at,
    }
}
