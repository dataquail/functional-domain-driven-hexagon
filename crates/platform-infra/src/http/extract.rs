use axum::body::Bytes;
use axum::extract::{FromRequest, FromRequestParts, RawPathParams, Request};
use axum::http::header;
use axum::http::request::Parts;
use contracts::decode::{decode_payload, decode_query};
use contracts::{DecodeFailure, DecodeKind, PathParams, Validate};
use serde::de::DeserializeOwned;

use crate::http::failure::HttpFailure;

/// The endpoint's path params, percent-decoded and built by their wire names.
#[derive(Debug, Clone, PartialEq)]
pub struct Path<T>(pub T);

impl<T: PathParams, S: Send + Sync> FromRequestParts<S> for Path<T> {
    type Rejection = HttpFailure;

    async fn from_request_parts(parts: &mut Parts, state: &S) -> Result<Self, HttpFailure> {
        let raw = RawPathParams::from_request_parts(parts, state)
            .await
            .map_err(|rejection| {
                HttpFailure::Decode(DecodeFailure::schema(
                    DecodeKind::Params,
                    rejection.body_text(),
                ))
            })?;
        let captures: Vec<(&str, &str)> = raw.iter().collect();
        T::from_path(|name| {
            captures
                .iter()
                .find(|(key, _)| *key == name)
                .map(|(_, value)| *value)
        })
        .map(Path)
        .map_err(HttpFailure::Decode)
    }
}

/// The form-urlencoded query; a repeated key fails.
#[derive(Debug, Clone, PartialEq)]
pub struct Query<T>(pub T);

impl<T: DeserializeOwned + Validate, S: Send + Sync> FromRequestParts<S> for Query<T> {
    type Rejection = HttpFailure;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, HttpFailure> {
        let query = parts.uri.query().unwrap_or_default();
        let pairs = url::form_urlencoded::parse(query.as_bytes())
            .map(|(key, value)| (key.into_owned(), value.into_owned()));
        decode_query(pairs).map(Query).map_err(HttpFailure::Decode)
    }
}

/// The JSON payload, media type checked first. Must be the handler's last argument.
#[derive(Debug, Clone, PartialEq)]
pub struct Payload<T>(pub T);

impl<T: DeserializeOwned + Validate, S: Send + Sync> FromRequest<S> for Payload<T> {
    type Rejection = HttpFailure;

    async fn from_request(request: Request, state: &S) -> Result<Self, HttpFailure> {
        let content_type = request
            .headers()
            .get(header::CONTENT_TYPE)
            .and_then(|value| value.to_str().ok())
            .map(str::to_owned);
        let body = Bytes::from_request(request, state)
            .await
            .map_err(|rejection| {
                HttpFailure::Decode(DecodeFailure::schema(
                    DecodeKind::Payload,
                    rejection.body_text(),
                ))
            })?;
        decode_payload(content_type.as_deref(), &body)
            .map(Payload)
            .map_err(HttpFailure::Decode)
    }
}
