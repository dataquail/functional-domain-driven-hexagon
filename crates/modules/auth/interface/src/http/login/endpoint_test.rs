// Coverage: the login flow (authorize URL, sealed cookie, 302) runs end to end in Playwright
// (acceptance auth.setup and login.spec); this file pins the PKCE cookie's name, TTL and codec.
use pretty_assertions::assert_eq;

use super::endpoint::login_endpoint;
use crate::http::oidc_pkce_cookie_util::{
    PKCE_COOKIE_MAX_AGE_MS, PKCE_COOKIE_NAME, PkcePayload, decode_pkce_payload, encode_pkce_payload,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;

fn base64url(raw: &str) -> String {
    URL_SAFE_NO_PAD.encode(raw)
}

#[test]
fn exports_a_callable_endpoint_factory() {
    let _endpoint = login_endpoint;
}

#[test]
fn uses_the_literal_cookie_name_browsers_and_the_callback_rely_on() {
    assert_eq!(PKCE_COOKIE_NAME, "oidc_pkce");
}

#[test]
fn uses_a_5_minute_ttl_long_enough_for_the_oidc_handshake_short_enough_on_abandon() {
    assert_eq!(PKCE_COOKIE_MAX_AGE_MS, 300_000);
}

#[test]
fn round_trips_state_and_code_verifier_through_base64url_json() {
    let original = PkcePayload {
        state: "abc123-state-token".to_owned(),
        code_verifier: "verifier-string-of-length-43+characters-required".to_owned(),
    };
    assert_eq!(
        decode_pkce_payload(&encode_pkce_payload(&original)),
        Some(original)
    );
}

#[test]
fn encodes_to_a_url_safe_string_no_plus_slash_or_equals() {
    let encoded = encode_pkce_payload(&PkcePayload {
        state: "state with spaces & special / chars+".to_owned(),
        code_verifier: "verifier?with=tricky&characters".to_owned(),
    });
    assert!(!encoded.contains(['+', '/', '=']), "{encoded}");
}

#[test]
fn rejects_malformed_base64url_input() {
    assert_eq!(decode_pkce_payload("!!!not-base64!!!"), None);
}

#[test]
fn rejects_valid_base64url_that_doesn_t_decode_to_json() {
    assert_eq!(
        decode_pkce_payload(&base64url("not valid json at all")),
        None
    );
}

#[test]
fn rejects_json_that_is_missing_the_state_field() {
    assert_eq!(
        decode_pkce_payload(&base64url(r#"{"codeVerifier":"v"}"#)),
        None
    );
}

#[test]
fn rejects_json_that_is_missing_the_code_verifier_field() {
    assert_eq!(decode_pkce_payload(&base64url(r#"{"state":"s"}"#)), None);
}

#[test]
fn rejects_json_whose_fields_have_the_wrong_types() {
    assert_eq!(
        decode_pkce_payload(&base64url(r#"{"state":42,"codeVerifier":"v"}"#)),
        None
    );
}

#[test]
fn rejects_a_json_null_payload_technically_valid_json() {
    assert_eq!(decode_pkce_payload(&base64url("null")), None);
}
