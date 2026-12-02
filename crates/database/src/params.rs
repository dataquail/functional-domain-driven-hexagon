use std::error::Error as StdError;

use time::{Date, OffsetDateTime};
use tokio_postgres::types::{IsNull, ToSql, Type, to_sql_checked};
use uuid::Uuid;

type ToSqlResult = Result<IsNull, Box<dyn StdError + Sync + Send>>;

/// A statement parameter that names its Postgres type, so a statement can be sent unnamed in one
/// round trip (behind a transaction pooler) or prepared with the same types (directly).
pub trait SqlParam: ToSql + Sync {
    fn pg_type(&self) -> Type;
}

/// A parameter type whose Postgres type does not depend on the value — `None` included.
pub trait StaticPgType {
    const PG_TYPE: Type;
}

impl<T: StaticPgType + ToSql + Sync> SqlParam for T {
    fn pg_type(&self) -> Type {
        T::PG_TYPE
    }
}

macro_rules! static_pg_type {
    ($($rust:ty => $pg:expr),* $(,)?) => {
        $(impl StaticPgType for $rust {
            const PG_TYPE: Type = $pg;
        })*
    };
}

static_pg_type! {
    bool => Type::BOOL,
    i16 => Type::INT2,
    i32 => Type::INT4,
    i64 => Type::INT8,
    f32 => Type::FLOAT4,
    f64 => Type::FLOAT8,
    String => Type::TEXT,
    &str => Type::TEXT,
    Uuid => Type::UUID,
    OffsetDateTime => Type::TIMESTAMPTZ,
    Date => Type::DATE,
    Vec<u8> => Type::BYTEA,
    serde_json::Value => Type::JSONB,
    Vec<Uuid> => Type::UUID_ARRAY,
    Vec<String> => Type::TEXT_ARRAY,
    Vec<i32> => Type::INT4_ARRAY,
    Vec<i64> => Type::INT8_ARRAY,
}

impl<T: StaticPgType> StaticPgType for Option<T> {
    const PG_TYPE: Type = T::PG_TYPE;
}

/// A `uuid[]` parameter, typed even when empty: `= ANY($1::uuid[])`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UuidArray(pub Vec<Uuid>);

/// A `text[]` parameter, typed even when empty: `= ANY($1::text[])`.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct TextArray(pub Vec<String>);

/// A `jsonb` parameter from any serialisable value.
#[derive(Clone, Debug, PartialEq)]
pub struct Jsonb(pub serde_json::Value);

pub fn uuid_array(values: impl IntoIterator<Item = Uuid>) -> UuidArray {
    UuidArray(values.into_iter().collect())
}

pub fn text_array<S: Into<String>>(values: impl IntoIterator<Item = S>) -> TextArray {
    TextArray(values.into_iter().map(Into::into).collect())
}

pub fn jsonb<T: serde::Serialize + ?Sized>(value: &T) -> Result<Jsonb, serde_json::Error> {
    serde_json::to_value(value).map(Jsonb)
}

macro_rules! delegate_to_sql {
    ($wrapper:ty, $pg:expr) => {
        impl StaticPgType for $wrapper {
            const PG_TYPE: Type = $pg;
        }

        impl ToSql for $wrapper {
            fn to_sql(&self, ty: &Type, out: &mut bytes::BytesMut) -> ToSqlResult {
                self.0.to_sql(ty, out)
            }

            fn accepts(ty: &Type) -> bool {
                *ty == $pg
            }

            to_sql_checked!();
        }
    };
}

delegate_to_sql!(UuidArray, Type::UUID_ARRAY);
delegate_to_sql!(TextArray, Type::TEXT_ARRAY);
delegate_to_sql!(Jsonb, Type::JSONB);
