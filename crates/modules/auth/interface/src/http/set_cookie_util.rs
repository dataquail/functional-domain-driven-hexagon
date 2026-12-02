use axum::http::StatusCode;
use axum::http::header::{LOCATION, SET_COOKIE};
use axum::response::{AppendHeaders, IntoResponse, Response};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SameSite {
    Strict,
    Lax,
}

/// `encodeURIComponent`: every byte but the unreserved marks is percent-encoded.
pub fn encode_uri_component(value: &str) -> String {
    value
        .bytes()
        .map(|byte| match byte {
            b'A'..=b'Z'
            | b'a'..=b'z'
            | b'0'..=b'9'
            | b'-'
            | b'_'
            | b'.'
            | b'!'
            | b'~'
            | b'*'
            | b'\''
            | b'('
            | b')' => char::from(byte).to_string(),
            other => format!("%{other:02X}"),
        })
        .collect()
}

/// An HttpOnly, never-Secure, `Path=/` cookie, serialized attribute for attribute as Effect's
/// `setCookiesUnsafe` writes it.
pub fn set_cookie(name: &str, value: &str, max_age_seconds: i64, same_site: SameSite) -> String {
    let same_site = match same_site {
        SameSite::Strict => "Strict",
        SameSite::Lax => "Lax",
    };
    format!(
        "{name}={}; Max-Age={max_age_seconds}; Path=/; HttpOnly; SameSite={same_site}",
        encode_uri_component(value)
    )
}

/// An empty 302 to `location`, setting each cookie in order.
pub fn found(location: String, cookies: Vec<String>) -> Response {
    (
        StatusCode::FOUND,
        [(LOCATION, location)],
        AppendHeaders(cookies.into_iter().map(|cookie| (SET_COOKIE, cookie))),
    )
        .into_response()
}
