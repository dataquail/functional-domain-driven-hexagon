// Coverage: logout's full flow needs a live issuer and runs in the acceptance login spec; the
// id_token hint is pinned by its util test, revocation by the session repository tests. This file
// pins the CookieCodec seal logout reads the session cookie through, without middleware.
use platform_infra::auth::CookieCodec;
use pretty_assertions::assert_eq;

use super::endpoint::logout_endpoint;

const SECRET: &str = "secret-of-at-least-32-bytes-padding-padding";

fn flip_last_char(value: &str) -> String {
    let body = value.get(..value.len() - 1).unwrap();
    if value.ends_with('A') {
        format!("{body}B")
    } else {
        format!("{body}A")
    }
}

#[test]
fn exports_a_callable_endpoint_factory() {
    let _endpoint = logout_endpoint;
}

#[test]
fn round_trips_a_signed_value_through_sign_verify() {
    let codec = CookieCodec::for_secret(SECRET);
    let signed = codec.sign("session-id-payload");
    assert_eq!(codec.verify(&signed), Some("session-id-payload".to_owned()));
}

#[test]
fn rejects_a_value_signed_with_a_different_secret_defends_against_forged_cookies() {
    let signed = CookieCodec::for_secret("secret-alpha-of-at-least-32-bytes-padding")
        .sign("session-id-payload");
    let other = CookieCodec::for_secret("secret-bravo-of-at-least-32-bytes-padding");
    assert_eq!(other.verify(&signed), None);
}

#[test]
fn rejects_a_value_with_no_signature_separator() {
    assert_eq!(
        CookieCodec::for_secret(SECRET).verify("no-dot-no-signature"),
        None
    );
}

#[test]
fn rejects_a_value_whose_signature_has_been_tampered_with() {
    let codec = CookieCodec::for_secret(SECRET);
    let signed = codec.sign("session-id-payload");
    assert_eq!(codec.verify(&flip_last_char(&signed)), None);
}

#[test]
fn rejects_a_value_whose_body_has_been_tampered_with_signature_no_longer_matches() {
    let codec = CookieCodec::for_secret(SECRET);
    let signed = codec.sign("session-id-payload");
    let signature = signed.get(signed.rfind('.').unwrap()..).unwrap();
    assert_eq!(codec.verify(&format!("different-payload{signature}")), None);
}

#[test]
fn rejects_a_leading_dot_value_would_resolve_to_empty_id() {
    assert_eq!(CookieCodec::for_secret(SECRET).verify(".something"), None);
}
