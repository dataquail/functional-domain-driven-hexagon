use std::convert::Infallible;

use authz::AuthzError;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use contracts::DecodeFailure;
use contracts::error::ApiError;
use contracts::http_errors::{Forbidden, NotFound, ServiceUnavailable};
use cqrs::{Defect, Failure};
use kernel::ddd::PersistenceUnavailable;
use kernel::ports::{AppAuthz, Forbidden as Denied, ResourceNotFound};

/// The tag of the declared error a response carries, read by the route's declared-error check.
#[derive(Debug, Clone, Copy)]
pub(crate) struct DeclaredTag(pub(crate) &'static str);

/// How an endpoint fails, each rendered exactly as `HttpApiBuilder` does.
#[derive(Debug)]
pub enum HttpFailure {
    /// A contract error: its status, `application/json`, `{"_tag": …}`. The route answers an
    /// empty 500 instead when the endpoint does not declare the tag.
    Declared {
        status: u16,
        tag: &'static str,
        body: String,
        from_middleware: bool,
    },
    /// Params, query or payload failed to decode: an empty 400, or the 415 text.
    Decode(DecodeFailure),
    /// An empty 500.
    Defect(Defect),
}

impl HttpFailure {
    pub fn declared(error: &dyn ApiError) -> Self {
        Self::Declared {
            status: error.status(),
            tag: error.tag(),
            body: error.body_json(),
            from_middleware: false,
        }
    }

    /// A failure of the auth middleware, which every authenticated endpoint may answer.
    pub fn from_middleware(error: &dyn ApiError) -> Self {
        Self::Declared {
            status: error.status(),
            tag: error.tag(),
            body: error.body_json(),
            from_middleware: true,
        }
    }

    pub fn defect(defect: Defect) -> Self {
        Self::Defect(defect)
    }

    /// A dispatch's failure: the expected half through `expected`, a defect as a 500.
    pub fn from_failure<E>(failure: Failure<E>, expected: impl FnOnce(E) -> Self) -> Self {
        match failure {
            Failure::Expected(error) => expected(error),
            Failure::Defect(defect) => Self::Defect(defect),
        }
    }
}

fn empty(status: StatusCode) -> Response {
    (status, ()).into_response()
}

fn status(code: u16) -> StatusCode {
    StatusCode::from_u16(code).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR)
}

impl IntoResponse for HttpFailure {
    fn into_response(self) -> Response {
        match self {
            Self::Declared {
                status: code,
                tag,
                body,
                from_middleware,
            } => {
                let mut response = (status(code), body).into_response();
                response.headers_mut().insert(
                    header::CONTENT_TYPE,
                    HeaderValue::from_static(contracts::decode::JSON_CONTENT_TYPE),
                );
                if !from_middleware {
                    response.extensions_mut().insert(DeclaredTag(tag));
                }
                response
            }
            Self::Decode(failure) => {
                let code = status(failure.status());
                match failure.content_type() {
                    Some(content_type) => {
                        let mut response = (code, failure.body()).into_response();
                        response
                            .headers_mut()
                            .insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
                        response
                    }
                    None => {
                        if let DecodeFailure::MalformedId { .. } = failure {
                            tracing::error!(%failure, "a path id is not a UUID");
                        }
                        empty(code)
                    }
                }
            }
            Self::Defect(defect) => {
                tracing::error!(%defect, "endpoint defect");
                empty(StatusCode::INTERNAL_SERVER_ERROR)
            }
        }
    }
}

/// A value an endpoint can fail with directly through `?`.
pub trait IntoHttpFailure {
    fn into_http_failure(self) -> HttpFailure;
}

impl IntoHttpFailure for HttpFailure {
    fn into_http_failure(self) -> HttpFailure {
        self
    }
}

impl IntoHttpFailure for Defect {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::Defect(self)
    }
}

impl IntoHttpFailure for DecodeFailure {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::Decode(self)
    }
}

impl IntoHttpFailure for Infallible {
    fn into_http_failure(self) -> HttpFailure {
        match self {}
    }
}

impl IntoHttpFailure for PersistenceUnavailable {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::declared(&recover_persistence_unavailable(self))
    }
}

impl IntoHttpFailure for Denied {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::declared(&Forbidden::with_message(self.message))
    }
}

impl IntoHttpFailure for ResourceNotFound {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::declared(&NotFound::with_message(self.message))
    }
}

impl<M: IntoHttpFailure> IntoHttpFailure for AuthzError<AppAuthz, M> {
    fn into_http_failure(self) -> HttpFailure {
        match self {
            Self::Denied(denied) => denied.into_http_failure(),
            Self::CheckFailure(unavailable) => unavailable.into_http_failure(),
            Self::ResourceMissing(missing) => missing.into_http_failure(),
            Self::Misconfigured(wrong) => HttpFailure::Defect(Defect::new(wrong)),
        }
    }
}

impl<E: IntoHttpFailure> IntoHttpFailure for Failure<E> {
    fn into_http_failure(self) -> HttpFailure {
        HttpFailure::from_failure(self, E::into_http_failure)
    }
}

impl From<Defect> for HttpFailure {
    fn from(defect: Defect) -> Self {
        Self::Defect(defect)
    }
}

impl From<DecodeFailure> for HttpFailure {
    fn from(failure: DecodeFailure) -> Self {
        Self::Decode(failure)
    }
}

impl From<PersistenceUnavailable> for HttpFailure {
    fn from(unavailable: PersistenceUnavailable) -> Self {
        unavailable.into_http_failure()
    }
}

impl<M: IntoHttpFailure> From<AuthzError<AppAuthz, M>> for HttpFailure {
    fn from(error: AuthzError<AppAuthz, M>) -> Self {
        error.into_http_failure()
    }
}

/// The transient-store signal as the contract's 503, which the endpoint's group declares.
pub fn recover_persistence_unavailable(unavailable: PersistenceUnavailable) -> ServiceUnavailable {
    ServiceUnavailable::with_message(unavailable.message)
}
