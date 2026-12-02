use std::sync::Arc;

use async_trait::async_trait;
use axum::extract::{FromRef, FromRequestParts};
use axum::http::HeaderMap;
use axum::http::request::Parts;
use contracts::http_errors::{ServiceUnavailable, Unauthorized};
use cqrs::Defect;
use kernel::ports::CurrentUser;
use tracing::Instrument;

use crate::auth::cookie_codec::CookieCodec;
use crate::auth::credentials::{read_bearer, read_cookie};
use crate::http::HttpFailure;

/// Why a request is not authenticated. "The store is down" (503, retry) is kept apart from
/// "your credential is bad" (401, sign in again), or a client would loop on re-auth. A lookup
/// that dies is an empty 500, as any defect is.
#[derive(Debug, Clone)]
pub enum AuthFailure {
    Unauthorized,
    StoreUnavailable,
    Defect(Defect),
}

/// Two defects are the same failure when they say the same thing.
impl PartialEq for AuthFailure {
    fn eq(&self, other: &Self) -> bool {
        match (self, other) {
            (Self::Unauthorized, Self::Unauthorized)
            | (Self::StoreUnavailable, Self::StoreUnavailable) => true,
            (Self::Defect(left), Self::Defect(right)) => left.to_string() == right.to_string(),
            _ => false,
        }
    }
}

impl Eq for AuthFailure {}

impl AuthFailure {
    pub fn into_http_failure(self) -> HttpFailure {
        match self {
            Self::Unauthorized => HttpFailure::from_middleware(&Unauthorized::new()),
            Self::StoreUnavailable => HttpFailure::from_middleware(
                &ServiceUnavailable::with_message("Auth store is unavailable"),
            ),
            Self::Defect(defect) => HttpFailure::defect(defect),
        }
    }
}

/// Resolves a request's caller (= `UserAuthMiddleware`). The live one is
/// [`CookieOrBearerAuthenticator`] over the auth module's [`CredentialResolver`].
#[async_trait]
pub trait Authenticator: Send + Sync + 'static {
    async fn authenticate(&self, headers: &HeaderMap) -> Result<CurrentUser, AuthFailure>;
}

/// What the auth module answers for a credential. Each also schedules its own sliding-TTL
/// touch, off the critical path.
#[async_trait]
pub trait CredentialResolver: Send + Sync + 'static {
    /// The raw bearer token; the resolver hashes it before it reaches a bus or a span.
    async fn resolve_bearer(&self, token: &str) -> Result<CurrentUser, AuthFailure>;
    /// A session id whose cookie signature has already been verified.
    async fn resolve_session(&self, session_id: &str) -> Result<CurrentUser, AuthFailure>;
}

/// A bearer token first (CLI, MCP), then the signed session cookie.
pub struct CookieOrBearerAuthenticator<R> {
    resolver: R,
    cookie_name: String,
    codec: CookieCodec,
}

impl<R: CredentialResolver> CookieOrBearerAuthenticator<R> {
    pub fn new(resolver: R, cookie_name: impl Into<String>, codec: CookieCodec) -> Self {
        Self {
            resolver,
            cookie_name: cookie_name.into(),
            codec,
        }
    }
}

#[async_trait]
impl<R: CredentialResolver> Authenticator for CookieOrBearerAuthenticator<R> {
    async fn authenticate(&self, headers: &HeaderMap) -> Result<CurrentUser, AuthFailure> {
        if let Some(token) = read_bearer(headers) {
            return self.resolver.resolve_bearer(&token).await;
        }
        let session_id = read_cookie(headers, &self.cookie_name)
            .and_then(|raw| self.codec.verify(&raw))
            .ok_or(AuthFailure::Unauthorized)?;
        self.resolver.resolve_session(&session_id).await
    }
}

/// The authenticated caller, as an extractor. Put it first among a handler's arguments, so a
/// request without a credential is a 401 however malformed the rest of it is. The router's
/// state must give an `Arc<dyn Authenticator>` (`FromRef`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Caller(pub CurrentUser);

impl<S> FromRequestParts<S> for Caller
where
    S: Send + Sync,
    Arc<dyn Authenticator>: FromRef<S>,
{
    type Rejection = HttpFailure;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, HttpFailure> {
        let authenticator = Arc::<dyn Authenticator>::from_ref(state);
        authenticator
            .authenticate(&parts.headers)
            .instrument(tracing::info_span!("auth.middleware"))
            .await
            .map(Caller)
            .map_err(AuthFailure::into_http_failure)
    }
}
