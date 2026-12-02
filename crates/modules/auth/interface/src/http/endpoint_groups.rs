use std::sync::Arc;

use auth_domain::ports::clients::oidc_client::OidcClient;
use axum::extract::FromRef;
use axum::{Extension, Router};
use cqrs::{CommandBus, QueryBus};
use platform_infra::auth::{Authenticator, CookieCodec};
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::callback::endpoint::callback_endpoint;
use super::create_token::endpoint::create_token_endpoint;
use super::device_approve::endpoint::device_approve_endpoint;
use super::list_tokens::endpoint::list_tokens_endpoint;
use super::login::endpoint::login_endpoint;
use super::logout::endpoint::logout_endpoint;
use super::me::endpoint::me_endpoint;
use super::revoke_token::endpoint::revoke_token_endpoint;
use crate::cli::endpoint_groups::cli_auth_routes;

/// What the auth endpoints resolve per request beside the buses (TS `httpDeps`): the OIDC client,
/// the cookie seal and the configured values they stamp into responses.
#[derive(Clone)]
pub struct AuthHttpDeps {
    pub oidc: Arc<dyn OidcClient>,
    pub codec: CookieCodec,
    pub app_url: String,
    pub identity_redirect_uri: String,
    pub session_cookie_name: String,
    pub session_ttl_seconds: i64,
    pub session_absolute_ttl_seconds: i64,
    pub api_token_default_ttl_days: i64,
    pub device_code_ttl_seconds: i64,
    pub device_poll_interval_seconds: i64,
}

/// The `auth`, `authSession`, `authTokens`, `authDevice` and `cliAuth` groups, over `deps`.
pub fn auth_routes<S>(router: Router<S>, deps: AuthHttpDeps) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let routes = Router::new();
    let routes = route(
        routes,
        endpoint("auth", "login")?,
        "AuthLive.login",
        login_endpoint,
    );
    let routes = route(
        routes,
        endpoint("auth", "callback")?,
        "AuthLive.callback",
        callback_endpoint,
    );
    let routes = route(
        routes,
        endpoint("auth", "logout")?,
        "AuthLive.logout",
        logout_endpoint,
    );
    let routes = route(
        routes,
        endpoint("authSession", "me")?,
        "AuthLive.me",
        me_endpoint,
    );
    let routes = route(
        routes,
        endpoint("authTokens", "create")?,
        "AuthLive.tokens.create",
        create_token_endpoint,
    );
    let routes = route(
        routes,
        endpoint("authTokens", "list")?,
        "AuthLive.tokens.list",
        list_tokens_endpoint,
    );
    let routes = route(
        routes,
        endpoint("authTokens", "revoke")?,
        "AuthLive.tokens.revoke",
        revoke_token_endpoint,
    );
    let routes = route(
        routes,
        endpoint("authDevice", "approve")?,
        "AuthLive.device.approve",
        device_approve_endpoint,
    );
    let routes = cli_auth_routes(routes)?;
    Ok(router.merge(routes.layer(Extension(deps))))
}
