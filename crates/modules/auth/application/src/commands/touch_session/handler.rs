use auth_domain::ports::repositories::session_repository::SessionRepository;
use auth_domain::session::root_ops::touch;
use auth_domain::session::specification::with_id;
use cqrs::{Failure, HandlerResult};
use kernel::ports::Clock;
use time::Duration;

use super::command::TouchSessionCommand;

/// Throttled: no write while the last use is younger than the threshold. A session revoked or
/// gone since the middleware's lookup, or a store outage, is swallowed: the request it rides on
/// was already authenticated.
#[tracing::instrument(name = "touchSessionHandler", skip_all)]
pub async fn touch_session_handler(
    sessions: &dyn SessionRepository,
    clock: &dyn Clock,
    command: TouchSessionCommand,
) -> HandlerResult<TouchSessionCommand> {
    let found = match sessions.find_one(&with_id(command.session_id)).await {
        Ok(found) => found.filter(|session| session.revoked_at.is_none()),
        Err(Failure::Expected(_)) => None,
        Err(Failure::Defect(defect)) => return Err(Failure::Defect(defect)),
    };
    let Some(session) = found else {
        return Ok(());
    };
    let now = clock.now();
    if now - session.last_used_at < Duration::seconds(command.threshold_seconds) {
        return Ok(());
    }
    match sessions
        .update_one(&touch(&session, now, command.ttl_seconds))
        .await
    {
        Ok(()) | Err(Failure::Expected(_)) => Ok(()),
        Err(Failure::Defect(defect)) => Err(Failure::Defect(defect)),
    }
}
