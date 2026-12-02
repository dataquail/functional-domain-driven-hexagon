use authz::AuthzError;
use axum::response::IntoResponse;
use cqrs::{Defect, Failure};
use kernel::ddd::PersistenceUnavailable;
use kernel::ports::{AppAuthz, ResourceNotFound};
use pretty_assertions::assert_eq;

use crate::http::{HttpFailure, IntoHttpFailure};

type ScopedError = AuthzError<AppAuthz, ResourceNotFound>;

fn status_and_tag(failure: HttpFailure) -> (u16, Option<&'static str>) {
    match failure {
        HttpFailure::Declared { status, tag, .. } => (status, Some(tag)),
        HttpFailure::Decode(_) => (400, None),
        HttpFailure::Defect(_) => (500, None),
    }
}

#[test]
fn a_check_whose_store_is_down_answers_503() {
    let error: ScopedError =
        AuthzError::CheckFailure(Failure::Expected(PersistenceUnavailable::new("down")));

    assert_eq!(
        status_and_tag(error.into_http_failure()),
        (503, Some("ServiceUnavailable"))
    );
}

#[tokio::test]
async fn a_check_whose_lookup_died_answers_an_empty_500() {
    let error: ScopedError = AuthzError::CheckFailure(Failure::Defect(Defect::msg("boom")));

    let response = error.into_http_failure().into_response();

    assert_eq!(response.status().as_u16(), 500);
    let body = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    assert!(body.is_empty());
}
