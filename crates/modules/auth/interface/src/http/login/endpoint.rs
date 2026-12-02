use axum::Extension;
use axum::response::Response;
use contracts::http_errors::InternalServerError;
use platform_infra::http::HttpFailure;

use crate::http::endpoint_groups::AuthHttpDeps;
use crate::http::oidc_pkce_cookie_util::{
    PKCE_COOKIE_MAX_AGE_MS, PKCE_COOKIE_NAME, PkcePayload, encode_pkce_payload,
};
use crate::http::set_cookie_util::{SameSite, found, set_cookie};

/// A 302 to the issuer's authorize URL, with state and verifier sealed in a cookie. Lax, so the
/// browser sends it on the issuer's cross-site redirect back; `Path=/`, so it rides the `/api/*`
/// proxy to the callback.
pub async fn login_endpoint(
    Extension(deps): Extension<AuthHttpDeps>,
) -> Result<Response, HttpFailure> {
    let authorize = deps.oidc.build_authorize().await.map_err(|failed| {
        HttpFailure::declared(&InternalServerError::with_message(failed.message))
    })?;
    let sealed = deps.codec.sign(&encode_pkce_payload(&PkcePayload {
        state: authorize.state,
        code_verifier: authorize.code_verifier,
    }));
    Ok(found(
        authorize.url,
        vec![set_cookie(
            PKCE_COOKIE_NAME,
            &sealed,
            PKCE_COOKIE_MAX_AGE_MS / 1000,
            SameSite::Lax,
        )],
    ))
}
