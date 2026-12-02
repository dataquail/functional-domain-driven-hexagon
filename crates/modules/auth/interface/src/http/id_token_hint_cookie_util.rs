use axum::http::HeaderMap;
use platform_infra::auth::read_cookie;

pub const ID_TOKEN_HINT_COOKIE_NAME: &str = "oidc_id_token_hint";

/// The id_token the callback stored, so logout can end the issuer session without a prompt.
pub fn read_id_token_hint(headers: &HeaderMap) -> Option<String> {
    read_cookie(headers, ID_TOKEN_HINT_COOKIE_NAME)
}
