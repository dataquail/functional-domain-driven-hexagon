use std::sync::Arc;

use async_trait::async_trait;
use auth_module::platform::{
    FindApiTokenByHashError, FindApiTokenByHashQuery, FindSessionError, FindSessionQuery,
    SessionId, TouchApiTokenCommand, TouchSessionCommand, credential_hash,
};
use cqrs::{CommandBus, Failure, QueryBus};
use kernel::ports::CurrentUser;
use platform_infra::auth::{
    AuthFailure, Authenticator, CookieCodec, CookieOrBearerAuthenticator, CredentialResolver,
};
use platform_infra::config::Config;
use platform_infra::runtime::ExecutionContext;

/// The auth module's answer for a credential (= `UserAuthMiddlewareLive`): a lookup over the
/// query bus, then a sliding-TTL touch that outlives the response.
struct AuthCredentialResolver {
    command_bus: CommandBus,
    query_bus: QueryBus,
    execution_context: ExecutionContext,
    session_ttl_seconds: i64,
    session_touch_threshold_seconds: i64,
    api_token_touch_threshold_seconds: i64,
}

/// Every lookup failure is spelled out, so a new one is a compile error here rather than a
/// silent 401; only an unreachable store is a 503, and a defect stays a defect (an empty 500).
fn store_or_reject<E>(failure: Failure<E>, unavailable: impl FnOnce(&E) -> bool) -> AuthFailure {
    match failure {
        Failure::Expected(error) if unavailable(&error) => AuthFailure::StoreUnavailable,
        Failure::Expected(_) => AuthFailure::Unauthorized,
        Failure::Defect(defect) => AuthFailure::Defect(defect),
    }
}

#[async_trait]
impl CredentialResolver for AuthCredentialResolver {
    async fn resolve_bearer(&self, token: &str) -> Result<CurrentUser, AuthFailure> {
        let api_token = self
            .query_bus
            .execute(FindApiTokenByHashQuery {
                token_hash: credential_hash(token),
            })
            .await
            .map_err(|failure| {
                store_or_reject(failure, |error| match error {
                    FindApiTokenByHashError::PersistenceUnavailable(_) => true,
                    FindApiTokenByHashError::ApiTokenNotFound
                    | FindApiTokenByHashError::ApiTokenExpired
                    | FindApiTokenByHashError::ApiTokenRevoked => false,
                })
            })?;
        let command_bus = self.command_bus.clone();
        let touch = TouchApiTokenCommand {
            api_token_id: api_token.id,
            threshold_seconds: self.api_token_touch_threshold_seconds,
        };
        self.execution_context.wait_until(async move {
            let _ = command_bus.execute(touch).await;
        });
        Ok(CurrentUser {
            session_id: api_token.id.to_string(),
            user_id: api_token.user_id,
        })
    }

    async fn resolve_session(&self, session_id: &str) -> Result<CurrentUser, AuthFailure> {
        let session_id: SessionId = session_id.parse().map_err(|_| AuthFailure::Unauthorized)?;
        let session = self
            .query_bus
            .execute(FindSessionQuery { session_id })
            .await
            .map_err(|failure| {
                store_or_reject(failure, |error| match error {
                    FindSessionError::PersistenceUnavailable(_) => true,
                    FindSessionError::SessionNotFound(_)
                    | FindSessionError::SessionExpired(_)
                    | FindSessionError::SessionRevoked(_) => false,
                })
            })?;
        let command_bus = self.command_bus.clone();
        let touch = TouchSessionCommand {
            session_id,
            ttl_seconds: self.session_ttl_seconds,
            threshold_seconds: self.session_touch_threshold_seconds,
        };
        self.execution_context.wait_until(async move {
            let _ = command_bus.execute(touch).await;
        });
        Ok(CurrentUser {
            session_id: session.id.to_string(),
            user_id: session.user_id,
        })
    }
}

/// The production authenticator: a bearer token first, then the signed session cookie.
pub(crate) fn live_authenticator(
    config: &Config,
    command_bus: &CommandBus,
    query_bus: &QueryBus,
    execution_context: &ExecutionContext,
) -> Arc<dyn Authenticator> {
    let resolver = AuthCredentialResolver {
        command_bus: command_bus.clone(),
        query_bus: query_bus.clone(),
        execution_context: execution_context.clone(),
        session_ttl_seconds: config.session_ttl_seconds,
        session_touch_threshold_seconds: config.session_touch_threshold_seconds,
        api_token_touch_threshold_seconds: config.api_token_touch_threshold_seconds,
    };
    Arc::new(CookieOrBearerAuthenticator::new(
        resolver,
        config.session_cookie_name.clone(),
        CookieCodec::new(config.session_cookie_secret.clone()),
    ))
}
