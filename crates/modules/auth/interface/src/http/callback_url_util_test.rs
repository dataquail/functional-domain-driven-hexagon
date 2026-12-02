use pretty_assertions::assert_eq;

use super::callback_url_util::build_callback_url;

const ENV: &str = "http://localhost:3001/api/auth/callback";

#[test]
fn uses_the_env_configured_uri_for_origin_path_preserves_the_api_prefix_that_next_strips() {
    let url = build_callback_url(ENV, "/auth/callback?code=abc&state=xyz");
    assert!(url.starts_with("http://localhost:3001/api/auth/callback?"));
}

#[test]
fn carries_the_query_string_from_the_inbound_request_unchanged() {
    let url = build_callback_url(ENV, "/auth/callback?code=abc&state=xyz");
    assert_eq!(
        url,
        "http://localhost:3001/api/auth/callback?code=abc&state=xyz"
    );
}

#[test]
fn handles_a_request_with_no_query_string() {
    assert_eq!(build_callback_url(ENV, "/auth/callback"), ENV);
}

#[test]
fn ignores_the_inbound_url_s_path_entirely_next_rewrite_trap() {
    let url = build_callback_url(ENV, "/totally/different/path?code=abc");
    assert_eq!(url, "http://localhost:3001/api/auth/callback?code=abc");
}

#[test]
fn preserves_multiple_values_for_the_same_query_key() {
    let url = build_callback_url(ENV, "/auth/callback?scope=openid&scope=profile&code=abc");
    assert_eq!(
        url,
        "http://localhost:3001/api/auth/callback?scope=openid&scope=profile&code=abc"
    );
}

#[test]
fn works_against_an_https_origin_production_shaped_redirect_uri() {
    let url = build_callback_url(
        "https://app.example.com/api/auth/callback",
        "/auth/callback?code=abc",
    );
    assert_eq!(url, "https://app.example.com/api/auth/callback?code=abc");
}
