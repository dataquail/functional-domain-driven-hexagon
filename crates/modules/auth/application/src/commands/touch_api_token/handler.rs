use auth_domain::api_token::root_ops::touch;
use auth_domain::api_token::specification::with_id;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use cqrs::{Failure, HandlerResult};
use kernel::ports::Clock;
use time::Duration;

use super::command::TouchApiTokenCommand;

/// Throttled, so a chatty CLI does not write on every call. A token revoked since the bearer
/// check, or a store outage, is swallowed: that request was already authorized.
#[tracing::instrument(name = "touchApiTokenHandler", skip_all)]
pub async fn touch_api_token_handler(
    tokens: &dyn ApiTokenRepository,
    clock: &dyn Clock,
    command: TouchApiTokenCommand,
) -> HandlerResult<TouchApiTokenCommand> {
    let found = match tokens.find_one(&with_id(command.api_token_id)).await {
        Ok(found) => found.filter(|token| token.revoked_at.is_none()),
        Err(Failure::Expected(_)) => None,
        Err(Failure::Defect(defect)) => return Err(Failure::Defect(defect)),
    };
    let Some(token) = found else {
        return Ok(());
    };
    let now = clock.now();
    if now - token.last_used_at < Duration::seconds(command.threshold_seconds) {
        return Ok(());
    }
    match tokens.update_one(&touch(&token, now)).await {
        Ok(()) | Err(Failure::Expected(_)) => Ok(()),
        Err(Failure::Defect(defect)) => Err(Failure::Defect(defect)),
    }
}
