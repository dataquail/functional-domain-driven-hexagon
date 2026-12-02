use axum::http::StatusCode;
use axum::http::header::{CONTENT_TYPE, LOCATION, SET_COOKIE};
use pretty_assertions::assert_eq;

use super::set_cookie_util::{SameSite, encode_uri_component, found, set_cookie};

#[test]
fn serializes_a_cookie_as_effect_s_set_cookies_unsafe_does() {
    assert_eq!(
        set_cookie("oidc_pkce", "abc.sig", 300, SameSite::Lax),
        "oidc_pkce=abc.sig; Max-Age=300; Path=/; HttpOnly; SameSite=Lax"
    );
    assert_eq!(
        set_cookie("session", "", 0, SameSite::Strict),
        "session=; Max-Age=0; Path=/; HttpOnly; SameSite=Strict"
    );
}

#[test]
fn percent_encodes_a_value_as_encode_uri_component_does() {
    assert_eq!(encode_uri_component("a b/c=d;é"), "a%20b%2Fc%3Dd%3B%C3%A9");
    assert_eq!(encode_uri_component("Az09-_.!~*'()"), "Az09-_.!~*'()");
}

#[test]
fn answers_an_empty_302_carrying_every_cookie_in_order() {
    let response = found(
        "http://app.test".to_owned(),
        vec!["a=1".to_owned(), "b=2".to_owned()],
    );
    assert_eq!(response.status(), StatusCode::FOUND);
    assert_eq!(response.headers()[LOCATION], "http://app.test");
    assert_eq!(response.headers().get(CONTENT_TYPE), None);
    let cookies: Vec<_> = response.headers().get_all(SET_COOKIE).iter().collect();
    assert_eq!(cookies, vec!["a=1", "b=2"]);
}
