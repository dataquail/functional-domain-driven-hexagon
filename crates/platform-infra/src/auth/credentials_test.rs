use axum::http::{HeaderMap, HeaderValue};
use pretty_assertions::assert_eq;

use crate::auth::{read_bearer, read_cookie};

fn headers(pairs: &[(&'static str, &'static str)]) -> HeaderMap {
    let mut headers = HeaderMap::new();
    for (name, value) in pairs {
        headers.append(*name, HeaderValue::from_static(value));
    }
    headers
}

#[test]
fn reads_a_bearer_token_whatever_the_schemes_case() {
    assert_eq!(
        read_bearer(&headers(&[("authorization", "Bearer pat_abc")])),
        Some("pat_abc".to_owned())
    );
    assert_eq!(
        read_bearer(&headers(&[("authorization", "  bEaReR   pat_abc  ")])),
        Some("pat_abc".to_owned())
    );
}

#[test]
fn ignores_another_scheme_or_an_empty_token() {
    assert_eq!(
        read_bearer(&headers(&[("authorization", "Basic abc")])),
        None
    );
    assert_eq!(
        read_bearer(&headers(&[("authorization", "Bearer   ")])),
        None
    );
    assert_eq!(
        read_bearer(&headers(&[("authorization", "Bearerpat_abc")])),
        None
    );
    assert_eq!(read_bearer(&HeaderMap::new()), None);
}

#[test]
fn reads_the_named_cookie_among_others() {
    let headers = headers(&[
        ("cookie", "theme=dark; session=abc.sig"),
        ("cookie", "other=1"),
    ]);
    assert_eq!(read_cookie(&headers, "session"), Some("abc.sig".to_owned()));
    assert_eq!(read_cookie(&headers, "missing"), None);
}

#[test]
fn treats_an_empty_cookie_as_absent() {
    assert_eq!(
        read_cookie(&headers(&[("cookie", "session=")]), "session"),
        None
    );
}
