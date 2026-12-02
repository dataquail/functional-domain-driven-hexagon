use std::str::FromStr;

use async_trait::async_trait;
use axum::http::{HeaderMap, HeaderValue};
use kernel::ddd::UserId;
use pretty_assertions::assert_eq;

use crate::auth::{
    AuthFailure, Authenticator, CookieCodec, CookieOrBearerAuthenticator, CredentialResolver,
    CurrentUser,
};

struct Resolver;

fn user(session_id: &str) -> CurrentUser {
    CurrentUser {
        session_id: session_id.to_owned(),
        user_id: UserId::from_str("00000000-0000-0000-0000-000000000001").unwrap(),
    }
}

#[async_trait]
impl CredentialResolver for Resolver {
    async fn resolve_bearer(&self, token: &str) -> Result<CurrentUser, AuthFailure> {
        match token {
            "pat_good" => Ok(user("token-id")),
            "pat_down" => Err(AuthFailure::StoreUnavailable),
            _ => Err(AuthFailure::Unauthorized),
        }
    }

    async fn resolve_session(&self, session_id: &str) -> Result<CurrentUser, AuthFailure> {
        Ok(user(session_id))
    }
}

fn authenticator() -> CookieOrBearerAuthenticator<Resolver> {
    CookieOrBearerAuthenticator::new(Resolver, "session", CookieCodec::for_secret("secret"))
}

fn with(name: &'static str, value: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(name, HeaderValue::from_str(value).unwrap());
    headers
}

#[tokio::test]
async fn a_bearer_token_takes_precedence_over_the_cookie() {
    let mut headers = with("authorization", "Bearer pat_good");
    let sealed = CookieCodec::for_secret("secret").sign("session-1");
    headers.insert(
        "cookie",
        HeaderValue::from_str(&format!("session={sealed}")).unwrap(),
    );
    assert_eq!(
        authenticator().authenticate(&headers).await,
        Ok(user("token-id"))
    );
}

#[tokio::test]
async fn a_signed_session_cookie_resolves_to_its_session() {
    let sealed = CookieCodec::for_secret("secret").sign("session-1");
    let headers = with("cookie", &format!("session={sealed}"));
    assert_eq!(
        authenticator().authenticate(&headers).await,
        Ok(user("session-1"))
    );
}

#[tokio::test]
async fn a_missing_or_forged_cookie_is_unauthorized() {
    let forged = CookieCodec::for_secret("other").sign("session-1");
    assert_eq!(
        authenticator().authenticate(&HeaderMap::new()).await,
        Err(AuthFailure::Unauthorized)
    );
    assert_eq!(
        authenticator()
            .authenticate(&with("cookie", &format!("session={forged}")))
            .await,
        Err(AuthFailure::Unauthorized)
    );
}

#[tokio::test]
async fn an_unavailable_store_is_kept_apart_from_a_bad_credential() {
    assert_eq!(
        authenticator()
            .authenticate(&with("authorization", "Bearer pat_down"))
            .await,
        Err(AuthFailure::StoreUnavailable)
    );
}

#[tokio::test]
async fn a_lookup_that_dies_answers_an_empty_500_and_only_an_unavailable_store_a_503() {
    use axum::body::to_bytes;
    use axum::response::IntoResponse;

    let died = AuthFailure::Defect(cqrs::Defect::msg("lookup panicked"))
        .into_http_failure()
        .into_response();
    let down = AuthFailure::StoreUnavailable
        .into_http_failure()
        .into_response();

    assert_eq!(died.status(), 500);
    assert_eq!(
        to_bytes(died.into_body(), usize::MAX).await.unwrap().len(),
        0
    );
    assert_eq!(down.status(), 503);
}
