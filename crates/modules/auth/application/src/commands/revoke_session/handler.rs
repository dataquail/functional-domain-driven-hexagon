use auth_domain::ports::repositories::session_repository::SessionRepository;
use cqrs::{Failure, HandlerResult};

use super::command::RevokeSessionCommand;

#[tracing::instrument(name = "revokeSessionHandler", skip_all)]
pub async fn revoke_session_handler(
    sessions: &dyn SessionRepository,
    command: RevokeSessionCommand,
) -> HandlerResult<RevokeSessionCommand> {
    match sessions.delete_one(command.session_id).await {
        Ok(()) | Err(Failure::Expected(_)) => Ok(()),
        Err(Failure::Defect(defect)) => Err(Failure::Defect(defect)),
    }
}
