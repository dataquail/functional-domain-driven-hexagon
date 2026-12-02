use auth_application::commands::revoke_session::command::RevokeSessionCommand;
use auth_domain::session::id::SessionId;
use axum::Extension;
use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;
use cqrs::CommandBus;
use platform_infra::auth::read_cookie;
use platform_infra::http::HttpFailure;

use crate::http::endpoint_groups::AuthHttpDeps;
use crate::http::id_token_hint_cookie_util::{ID_TOKEN_HINT_COOKIE_NAME, read_id_token_hint};
use crate::http::set_cookie_util::{SameSite, found, set_cookie};

/// Reads the session cookie itself rather than through the middleware: logout must work even
/// when the session is already gone. An unreachable issuer still gets a local logout.
pub async fn logout_endpoint(
    Extension(deps): Extension<AuthHttpDeps>,
    State(command_bus): State<CommandBus>,
    headers: HeaderMap,
) -> Result<Response, HttpFailure> {
    let session_id = read_cookie(&headers, &deps.session_cookie_name)
        .and_then(|raw| deps.codec.verify(&raw))
        .and_then(|id| id.parse::<SessionId>().ok());
    if let Some(session_id) = session_id {
        command_bus
            .execute(RevokeSessionCommand { session_id })
            .await
            .map_err(|failure| HttpFailure::from_failure(failure, |never| match never {}))?;
    }
    let end_session_url = deps
        .oidc
        .build_end_session_url(read_id_token_hint(&headers).as_deref())
        .await
        .unwrap_or_else(|_| deps.app_url.clone());
    Ok(found(
        end_session_url,
        vec![
            set_cookie(&deps.session_cookie_name, "", 0, SameSite::Strict),
            set_cookie(ID_TOKEN_HINT_COOKIE_NAME, "", 0, SameSite::Lax),
        ],
    ))
}
