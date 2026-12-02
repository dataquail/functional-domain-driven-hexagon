use auth_application::commands::sign_in::command::{SignInCommand, SignInError};
use axum::Extension;
use axum::extract::State;
use axum::http::{HeaderMap, Uri};
use axum::response::Response;
use contracts::http_errors::Unauthorized;
use cqrs::CommandBus;
use platform_infra::auth::read_cookie;
use platform_infra::http::{HttpFailure, recover_persistence_unavailable};

use crate::http::callback_url_util::build_callback_url;
use crate::http::endpoint_groups::AuthHttpDeps;
use crate::http::id_token_hint_cookie_util::ID_TOKEN_HINT_COOKIE_NAME;
use crate::http::oidc_pkce_cookie_util::{PKCE_COOKIE_NAME, decode_pkce_payload};
use crate::http::set_cookie_util::{SameSite, found, set_cookie};

fn unauthorized(message: impl Into<String>) -> HttpFailure {
    HttpFailure::declared(&Unauthorized::with_message(message))
}

/// Both provisioning failures read the same: telling them apart would tell whoever controls the
/// IdP account whether an email is already registered here.
fn to_http(error: SignInError) -> HttpFailure {
    match error {
        SignInError::IdentityMissingEmail(_) | SignInError::IdentityEmailAlreadyRegistered(_) => {
            unauthorized("Cannot provision a user for this identity.")
        }
        SignInError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Checks the sealed PKCE cookie before any exchange (the CSRF/replay guard), exchanges the code,
/// signs the caller in and answers a 302 to the app with the session and id_token hint set.
pub async fn callback_endpoint(
    Extension(deps): Extension<AuthHttpDeps>,
    State(command_bus): State<CommandBus>,
    uri: Uri,
    headers: HeaderMap,
) -> Result<Response, HttpFailure> {
    let sealed = read_cookie(&headers, PKCE_COOKIE_NAME)
        .ok_or_else(|| unauthorized("Missing OIDC state cookie"))?;
    let verified = deps
        .codec
        .verify(&sealed)
        .ok_or_else(|| unauthorized("Invalid OIDC state cookie"))?;
    let pkce = decode_pkce_payload(&verified)
        .ok_or_else(|| unauthorized("Malformed OIDC state cookie"))?;
    let request_uri = uri
        .path_and_query()
        .map_or(uri.path(), |path| path.as_str());
    let callback_url = build_callback_url(&deps.identity_redirect_uri, request_uri);
    let exchange = deps
        .oidc
        .exchange_code(&callback_url, &pkce.state, &pkce.code_verifier)
        .await
        .map_err(|failed| unauthorized(failed.message))?;
    let signed_in = command_bus
        .execute(SignInCommand {
            subject: exchange.subject,
            email: exchange.email,
            email_verified: exchange.email_verified,
            ttl_seconds: deps.session_ttl_seconds,
            absolute_ttl_seconds: deps.session_absolute_ttl_seconds,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(found(
        deps.app_url.clone(),
        vec![
            set_cookie(
                &deps.session_cookie_name,
                &deps.codec.sign(&signed_in.session_id.to_string()),
                deps.session_ttl_seconds,
                SameSite::Strict,
            ),
            set_cookie(
                ID_TOKEN_HINT_COOKIE_NAME,
                exchange.id_token.as_deref().unwrap_or_default(),
                deps.session_absolute_ttl_seconds,
                SameSite::Lax,
            ),
            set_cookie(PKCE_COOKIE_NAME, "", 0, SameSite::Lax),
        ],
    ))
}
