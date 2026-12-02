use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use pretty_assertions::assert_eq;

use super::oidc_pkce_cookie_util::{PkcePayload, decode_pkce_payload, encode_pkce_payload};

fn base64url(raw: &str) -> String {
    URL_SAFE_NO_PAD.encode(raw)
}

#[test]
fn round_trips_a_payload() {
    let payload = PkcePayload {
        state: "st-123".to_owned(),
        code_verifier: "cv-abc-XYZ_0".to_owned(),
    };
    assert_eq!(
        decode_pkce_payload(&encode_pkce_payload(&payload)),
        Some(payload)
    );
}

#[test]
fn returns_none_for_non_base64url_non_json_input() {
    assert_eq!(decode_pkce_payload("not valid base64url !!!"), None);
}

#[test]
fn returns_none_when_a_required_field_is_missing() {
    assert_eq!(
        decode_pkce_payload(&base64url(r#"{"state":"only-state"}"#)),
        None
    );
}

#[test]
fn returns_none_when_a_field_is_the_wrong_type() {
    assert_eq!(
        decode_pkce_payload(&base64url(r#"{"state":"s","codeVerifier":42}"#)),
        None
    );
}

#[test]
fn returns_none_for_a_json_primitive_rather_than_an_object() {
    assert_eq!(decode_pkce_payload(&base64url(r#""just a string""#)), None);
}
