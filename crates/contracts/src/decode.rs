//! How a request is decoded, and what each failure answers — Effect `HttpApiBuilder`'s order.
//!
//! 1. Route: an unknown path, or a known path with an unrouted method, is an empty `404`.
//! 2. The endpoint's middleware (`UserAuthMiddleware`) runs first, so a request with no
//!    credential is a `401` however malformed the rest of it is.
//! 3. Path params, then the query, then the payload are decoded. A schema failure in any of
//!    them is an empty `400` with no `Content-Type` ([`DecodeFailure::Schema`]).
//! 4. An endpoint with a payload checks the body's media type before reading it: lowercased,
//!    parameters dropped, `application/json` when the header is absent; anything else is a
//!    `415` `text/plain` `Unsupported content-type: <type>`. An endpoint without a payload
//!    ignores the body entirely.
//! 5. A JSON body that is empty is decoded as `undefined` and fails; one that is not JSON fails.
//!    Unknown keys are ignored everywhere, and an optional key sent as `null` is absent.
//!
//! A handler's defect, or a typed failure the endpoint did not declare, is an empty `500` with
//! no `Content-Type`. A `Schema.Void` success is an empty `200` with no `Content-Type`; any
//! other success is a `200` `application/json`.

use serde::de::DeserializeOwned;
use serde_json::{Map, Value};

use crate::ids;

pub const ROUTE_NOT_FOUND_STATUS: u16 = 404;
pub const DEFECT_STATUS: u16 = 500;
pub const SUCCESS_STATUS: u16 = 200;
pub const JSON_CONTENT_TYPE: &str = "application/json";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeKind {
    Params,
    Query,
    Payload,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum DecodeFailure {
    /// The input does not satisfy its schema: an empty `400`.
    #[error("{kind:?} failed its schema: {reason}")]
    Schema { kind: DecodeKind, reason: String },
    /// The body's media type is not one the endpoint decodes: `415` `text/plain`.
    #[error("Unsupported content-type: {media_type}")]
    UnsupportedMediaType { media_type: String },
    /// A path id that is not a UUID. The TS brands accept any string, so the TS server only
    /// fails once the id reaches SQL — an empty `500` for every endpoint that queries by it.
    #[error("path param {param} is not a UUID: {value:?}")]
    MalformedId { param: &'static str, value: String },
}

impl DecodeFailure {
    pub fn schema(kind: DecodeKind, reason: impl Into<String>) -> Self {
        Self::Schema {
            kind,
            reason: reason.into(),
        }
    }

    pub fn status(&self) -> u16 {
        match self {
            Self::Schema { .. } => 400,
            Self::UnsupportedMediaType { .. } => 415,
            Self::MalformedId { .. } => DEFECT_STATUS,
        }
    }

    pub fn content_type(&self) -> Option<&'static str> {
        match self {
            Self::UnsupportedMediaType { .. } => Some("text/plain"),
            Self::Schema { .. } | Self::MalformedId { .. } => None,
        }
    }

    pub fn body(&self) -> String {
        match self {
            Self::UnsupportedMediaType { .. } => self.to_string(),
            Self::Schema { .. } | Self::MalformedId { .. } => String::new(),
        }
    }
}

/// The checks a schema adds beyond its shape, and the transformations it applies (`Trim`).
pub trait Validate: Sized {
    /// Only a struct with no fields decodes from a JSON array as well as an object.
    const ACCEPTS_ARRAY: bool = false;

    fn validate(self) -> Result<Self, String>;
}

/// `MediaType.normalize`.
pub fn normalize_media_type(content_type: &str) -> String {
    let normalized = content_type.to_lowercase();
    let normalized = normalized.trim();
    match normalized.split_once(';') {
        Some((media_type, _)) => media_type.trim().to_owned(),
        None => normalized.to_owned(),
    }
}

pub fn decode_payload<T: DeserializeOwned + Validate>(
    content_type: Option<&str>,
    body: &[u8],
) -> Result<T, DecodeFailure> {
    let media_type = normalize_media_type(content_type.unwrap_or(JSON_CONTENT_TYPE));
    if media_type != JSON_CONTENT_TYPE {
        return Err(DecodeFailure::UnsupportedMediaType { media_type });
    }
    let failure = |reason: String| DecodeFailure::schema(DecodeKind::Payload, reason);
    if body.is_empty() {
        return Err(failure("Expected a body, got undefined".to_owned()));
    }
    let value: Value = serde_json::from_slice(body)
        .map_err(|_| failure("Expected a valid JSON body".to_owned()))?;
    decode_value(value).map_err(failure)
}

/// Decodes the query from its pairs, already form-urlencoded-decoded (`+` is a space). A key
/// given twice becomes an array, which no query field accepts.
pub fn decode_query<T, I, K, V>(pairs: I) -> Result<T, DecodeFailure>
where
    T: DeserializeOwned + Validate,
    I: IntoIterator<Item = (K, V)>,
    K: Into<String>,
    V: Into<String>,
{
    let mut object = Map::new();
    for (key, value) in pairs {
        let value = Value::String(value.into());
        match object.entry(key.into()) {
            serde_json::map::Entry::Vacant(entry) => {
                entry.insert(value);
            }
            serde_json::map::Entry::Occupied(mut entry) => match entry.get_mut() {
                Value::Array(values) => values.push(value),
                existing => *existing = Value::Array(vec![existing.take(), value]),
            },
        }
    }
    decode_value(Value::Object(object))
        .map_err(|reason| DecodeFailure::schema(DecodeKind::Query, reason))
}

fn decode_value<T: DeserializeOwned + Validate>(value: Value) -> Result<T, String> {
    if value.is_array() && !T::ACCEPTS_ARRAY {
        return Err("Expected object".to_owned());
    }
    serde_json::from_value::<T>(value)
        .map_err(|error| error.to_string())?
        .validate()
}

/// One path segment's type, from its already percent-decoded text.
pub trait PathParam: Sized {
    fn from_segment(param: &'static str, raw: &str) -> Result<Self, DecodeFailure>;
}

impl PathParam for String {
    fn from_segment(_: &'static str, raw: &str) -> Result<Self, DecodeFailure> {
        Ok(raw.to_owned())
    }
}

macro_rules! id_path_param {
    ($($id:ident),+) => {$(
        impl PathParam for ids::$id {
            fn from_segment(param: &'static str, raw: &str) -> Result<Self, DecodeFailure> {
                raw.parse().map_err(|_| DecodeFailure::MalformedId { param, value: raw.to_owned() })
            }
        }
    )+};
}

id_path_param!(
    UserId,
    TodoId,
    OrganizationId,
    InvitationId,
    SubscriptionId,
    ApiTokenId
);

/// An endpoint's `params` struct, built from the router's captures by name.
pub trait PathParams: Sized {
    fn from_path<'a>(lookup: impl Fn(&str) -> Option<&'a str>) -> Result<Self, DecodeFailure>;
}

pub fn path_segment<'a, T: PathParam>(
    lookup: &impl Fn(&str) -> Option<&'a str>,
    param: &'static str,
) -> Result<T, DecodeFailure> {
    let raw = lookup(param)
        .ok_or_else(|| DecodeFailure::schema(DecodeKind::Params, format!("Missing key {param}")))?;
    T::from_segment(param, raw)
}

/// Declares a params struct whose fields are named by their wire (`camelCase`) key.
macro_rules! path_params {
    ($(#[$meta:meta])* $name:ident { $($field:ident : $ty:ty = $key:literal),+ $(,)? }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, PartialEq, Eq)]
        pub struct $name {
            $(pub $field: $ty,)+
        }

        impl $crate::decode::PathParams for $name {
            fn from_path<'a>(
                lookup: impl Fn(&str) -> Option<&'a str>,
            ) -> Result<Self, $crate::decode::DecodeFailure> {
                Ok(Self { $($field: $crate::decode::path_segment(&lookup, $key)?,)+ })
            }
        }
    };
}

pub(crate) use path_params;

/// Field checks shared by the contract modules.
pub(crate) mod check {
    use crate::js;

    pub fn length_between(field: &str, value: &str, min: usize, max: usize) -> Result<(), String> {
        let length = js::length(value);
        if length < min {
            return Err(format!(
                "{field}: Expected a value with a length of at least {min}"
            ));
        }
        if length > max {
            return Err(format!(
                "{field}: Expected a value with a length of at most {max}"
            ));
        }
        Ok(())
    }

    /// `Schema.Trim.check(Schema.isNonEmpty())`.
    pub fn trimmed_non_empty(field: &str, value: String) -> Result<String, String> {
        let trimmed = js::trim(&value);
        if trimmed.is_empty() {
            return Err(format!(
                "{field}: Expected a value with a length of at least 1"
            ));
        }
        Ok(trimmed.to_owned())
    }

    pub fn between(field: &str, value: i64, min: i64, max: i64) -> Result<(), String> {
        if (min..=max).contains(&value) {
            Ok(())
        } else {
            Err(format!("{field}: Expected a value between {min} and {max}"))
        }
    }
}

/// Serde adapters for the Effect schemas serde has no equivalent of.
pub mod serde_js {
    use serde::{Deserialize, Deserializer, Serializer};

    use crate::js;

    /// `Schema.Int` from a JSON number: any number that is a safe integer, so `30.0` and `1e3`
    /// are integers and `1.5` is not.
    pub fn int<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        let value = f64::deserialize(deserializer)?;
        js::safe_integer(value).ok_or_else(|| serde::de::Error::custom("Expected an integer"))
    }

    /// An optional `Schema.Int` key; `null` is absent, as Effect's JSON codec decodes it.
    pub fn optional_int<'de, D: Deserializer<'de>>(
        deserializer: D,
    ) -> Result<Option<i64>, D::Error> {
        Option::<f64>::deserialize(deserializer)?
            .map(|value| {
                js::safe_integer(value)
                    .ok_or_else(|| serde::de::Error::custom("Expected an integer"))
            })
            .transpose()
    }

    /// `Schema.NumberFromString.check(Schema.isInt())`.
    pub fn int_from_string<'de, D: Deserializer<'de>>(deserializer: D) -> Result<i64, D::Error> {
        let raw = String::deserialize(deserializer)?;
        js::safe_integer(js::number_from_string(&raw))
            .ok_or_else(|| serde::de::Error::custom("Expected an integer"))
    }

    pub fn int_to_string<S: Serializer>(value: &i64, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(value)
    }

    /// `Schema.NullOr`: the key is required, its value may be `null`.
    pub fn nullable<'de, D, T>(deserializer: D) -> Result<Option<T>, D::Error>
    where
        D: Deserializer<'de>,
        T: Deserialize<'de>,
    {
        Option::<T>::deserialize(deserializer)
    }
}
