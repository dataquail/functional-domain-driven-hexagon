//! `CustomHttpApiError.ts`: the generic status errors, each `{ _tag, message? }`.
//!
//! `message` is optional in the schema but always present on the wire (`""` when unset).

use serde::{Deserialize, Serialize};

macro_rules! http_errors {
    ($($name:ident = $status:literal),+ $(,)?) => {$(
        #[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
        #[serde(tag = "_tag")]
        #[error("{}: {message}", stringify!($name))]
        pub struct $name {
            #[serde(default)]
            pub message: String,
        }

        impl $name {
            pub fn new() -> Self {
                Self::default()
            }

            pub fn with_message(message: impl Into<String>) -> Self {
                Self { message: message.into() }
            }
        }

        crate::error::api_error!($name, $status);
    )+

        /// Every generic error as `(tag, status)`.
        pub const ALL: &[(&str, u16)] = &[$((stringify!($name), $status)),+];
    };
}

http_errors! {
    BadRequest = 400,
    Unauthorized = 401,
    PaymentRequired = 402,
    Forbidden = 403,
    NotFound = 404,
    MethodNotAllowed = 405,
    NotAcceptable = 406,
    ProxyAuthenticationRequired = 407,
    RequestTimeout = 408,
    Conflict = 409,
    Gone = 410,
    LengthRequired = 411,
    PreconditionFailed = 412,
    PayloadTooLarge = 413,
    URITooLong = 414,
    UnsupportedMediaType = 415,
    RangeNotSatisfiable = 416,
    ExpectationFailed = 417,
    UnprocessableEntity = 422,
    TooEarly = 425,
    TooManyRequests = 429,
    RequestHeaderFieldsTooLarge = 431,
    UnavailableForLegalReasons = 451,
    InternalServerError = 500,
    NotImplemented = 501,
    BadGateway = 502,
    ServiceUnavailable = 503,
    GatewayTimeout = 504,
    HTTPVersionNotSupported = 505,
}
