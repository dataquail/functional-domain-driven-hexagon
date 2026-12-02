use axum::http::HeaderMap;
use axum::http::header::{AUTHORIZATION, COOKIE};

const BEARER: &str = "bearer";

/// The token of `Authorization: Bearer <token>` (scheme case-insensitive), if there is one.
pub fn read_bearer(headers: &HeaderMap) -> Option<String> {
    let header = headers.get(AUTHORIZATION)?.to_str().ok()?.trim();
    let scheme = header.get(..BEARER.len())?;
    let rest = &header[BEARER.len()..];
    if !scheme.eq_ignore_ascii_case(BEARER) || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let token = rest.trim();
    (!token.is_empty()).then(|| token.to_owned())
}

/// The non-empty value of the cookie named `name`, from every `Cookie` header.
pub fn read_cookie(headers: &HeaderMap, name: &str) -> Option<String> {
    headers
        .get_all(COOKIE)
        .iter()
        .filter_map(|header| header.to_str().ok())
        .flat_map(cookie::Cookie::split_parse)
        .filter_map(Result::ok)
        .find(|cookie| cookie.name() == name)
        .map(|cookie| cookie.value().to_owned())
        .filter(|value| !value.is_empty())
}
