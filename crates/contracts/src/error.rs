//! How a declared failure reaches the wire.
//!
//! An error an endpoint declares answers with its `httpApiStatus`, `Content-Type:
//! application/json`, and the error encoded through its schema: `_tag` first, then the
//! fields in declaration order. A `Schema.TaggedError` is an `Error`, so `message` is always
//! present — an error built without one encodes `"message":""`.

/// A contract error, as the HTTP layer renders it. Object-safe, so a handler can return any
/// error of its endpoint's declared set.
pub trait ApiError {
    fn status(&self) -> u16;
    fn tag(&self) -> &'static str;
    /// The exact response body bytes.
    fn body_json(&self) -> String;
    fn body(&self) -> serde_json::Value;
}

/// The statically known half of [`ApiError`].
pub trait TaggedApiError: ApiError {
    const TAG: &'static str;
    const STATUS: u16;
}

macro_rules! api_error {
    ($name:ident, $status:literal) => {
        impl $crate::error::TaggedApiError for $name {
            const TAG: &'static str = stringify!($name);
            const STATUS: u16 = $status;
        }

        impl $crate::error::ApiError for $name {
            fn status(&self) -> u16 {
                $status
            }

            fn tag(&self) -> &'static str {
                stringify!($name)
            }

            fn body_json(&self) -> String {
                serde_json::to_string(self).unwrap_or_default()
            }

            fn body(&self) -> serde_json::Value {
                serde_json::to_value(self).unwrap_or_default()
            }
        }
    };
}

pub(crate) use api_error;

/// Declares a contract error: a struct serialized with `_tag` first.
macro_rules! contract_error {
    (
        $(#[$meta:meta])*
        $name:ident = $status:literal { $($field:ident : $ty:ty),* $(,)? }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize, thiserror::Error)]
        #[serde(tag = "_tag", rename_all = "camelCase")]
        #[error("{message}")]
        pub struct $name {
            $(pub $field: $ty,)*
        }

        $crate::error::api_error!($name, $status);
    };
}

pub(crate) use contract_error;
