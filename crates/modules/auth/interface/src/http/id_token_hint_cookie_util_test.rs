use axum::http::{HeaderMap, HeaderValue, header};
use pretty_assertions::assert_eq;

use super::id_token_hint_cookie_util::{ID_TOKEN_HINT_COOKIE_NAME, read_id_token_hint};

fn cookies(raw: &str) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(header::COOKIE, HeaderValue::from_str(raw).unwrap());
    headers
}

#[test]
fn returns_the_id_token_the_callback_stored_so_logout_can_end_the_issuer_session_silently() {
    let headers = cookies(&format!("{ID_TOKEN_HINT_COOKIE_NAME}=eyJ.id.token"));
    assert_eq!(
        read_id_token_hint(&headers),
        Some("eyJ.id.token".to_owned())
    );
}

#[test]
fn returns_none_when_the_cookie_is_absent_or_cleared_and_logout_asks_the_issuer_to_confirm() {
    assert_eq!(read_id_token_hint(&HeaderMap::new()), None);
    let cleared = cookies(&format!("{ID_TOKEN_HINT_COOKIE_NAME}="));
    assert_eq!(read_id_token_hint(&cleared), None);
}
