use cqrs::HandlerResult;
use database::rows::SessionRow;
use database::{Database, translate_database_errors};
use kernel::ddd::UserId;
use kernel::ports::Clock;

use super::query::{FindSessionError, FindSessionQuery, SessionLifecycle, SessionView};

#[tracing::instrument(name = "findSessionHandler", skip_all)]
pub async fn find_session_handler(
    database: &Database,
    clock: &dyn Clock,
    query: FindSessionQuery,
) -> HandlerResult<FindSessionQuery> {
    let lifecycle = SessionLifecycle {
        session_id: query.session_id,
    };
    let row: Option<SessionRow> = database
        .maybe_row(
            "SELECT * FROM auth.sessions WHERE id = $1",
            &[&query.session_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    let Some(row) = row else {
        return Err(FindSessionError::SessionNotFound(lifecycle).into());
    };
    if row.revoked_at.is_some() {
        return Err(FindSessionError::SessionRevoked(lifecycle).into());
    }
    let now = clock.now();
    if row.expires_at <= now || row.absolute_expires_at <= now {
        return Err(FindSessionError::SessionExpired(lifecycle).into());
    }
    Ok(SessionView {
        id: query.session_id,
        user_id: UserId::new(row.user_id),
    })
}
