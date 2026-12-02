#![forbid(unsafe_code)]

mod client;
mod config;
mod connection;
mod decode;
mod error;
mod identifier;
pub mod migrator;
mod params;
pub mod rows;
mod scope;
#[cfg(not(target_arch = "wasm32"))]
pub mod testing;
mod translate;

pub use client::Database;
pub use config::{Config, PoolSettings, StatementMode, requires_tls};
#[cfg(target_arch = "wasm32")]
pub use connection::{Connect, ConnectError, ConnectFuture};
pub use decode::FromRow;
pub use error::{
    DatabaseDefect, DatabaseError, DatabaseErrorKind, DatabaseFailure, DatabaseUnavailable,
    map_pool_error, map_sql_error,
};
pub use identifier::identifier;
pub use params::{
    Jsonb, SqlParam, StaticPgType, TextArray, UuidArray, jsonb, text_array, uuid_array,
};
pub use scope::{ConnectionScope, Savepoint, Transaction};
pub use translate::{translate_database_errors, translate_persistence_unavailable};

pub use tokio_postgres::types::{FromSql, ToSql, Type};
pub use tokio_postgres::{Error as PgError, Row};

#[cfg(test)]
mod client_integration_test;
#[cfg(test)]
mod config_test;
#[cfg(test)]
mod decode_integration_test;
#[cfg(test)]
mod error_test;
#[cfg(test)]
mod migrator_integration_test;
#[cfg(test)]
mod migrator_test;
#[cfg(test)]
mod params_test;
#[cfg(test)]
mod pooler_integration_test;
#[cfg(test)]
mod scope_integration_test;
#[cfg(test)]
mod translate_test;
