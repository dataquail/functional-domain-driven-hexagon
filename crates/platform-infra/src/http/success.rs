use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde::Serialize;

/// A `200 application/json` success, encoded in field declaration order.
#[derive(Debug, Clone, PartialEq)]
pub struct ApiJson<T>(pub T);

impl<T: Serialize> IntoResponse for ApiJson<T> {
    fn into_response(self) -> Response {
        match serde_json::to_vec(&self.0) {
            Ok(body) => {
                let mut response = (StatusCode::OK, body).into_response();
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(contracts::decode::JSON_CONTENT_TYPE),
                );
                response
            }
            Err(error) => {
                tracing::error!(%error, "a success did not encode");
                (StatusCode::INTERNAL_SERVER_ERROR, ()).into_response()
            }
        }
    }
}

/// A `Schema.Void` success: an empty 200 with no `Content-Type`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EmptyBody;

impl IntoResponse for EmptyBody {
    fn into_response(self) -> Response {
        (StatusCode::OK, ()).into_response()
    }
}
