use std::error::Error as StdError;
use std::fmt;

use crate::connection::{PoolError, map_backend_error};
use tokio_postgres::error::SqlState;

const UNIQUE_VIOLATION: &str = "23505";
const FOREIGN_KEY_VIOLATION: &str = "23503";

// The SQLSTATEs Effect's pg driver marks retryable, plus the server-going-away and out-of-resources classes.
const TRANSIENT_CODES: [&str; 4] = ["40P01", "40001", "55P03", "57014"];
const TRANSIENT_CLASSES: [&str; 3] = ["08", "57P", "53"];

pub type BoxError = Box<dyn StdError + Send + Sync + 'static>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DatabaseErrorKind {
    UniqueViolation,
    ForeignKeyViolation,
}

impl DatabaseErrorKind {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UniqueViolation => "unique_violation",
            Self::ForeignKeyViolation => "foreign_key_violation",
        }
    }
}

/// A permanent failure the application is expected to translate (e.g. `unique_violation` → `UserAlreadyExists`).
#[derive(Debug, thiserror::Error)]
#[error("DatabaseError: {message}")]
pub struct DatabaseError {
    pub kind: DatabaseErrorKind,
    pub constraint: Option<String>,
    pub message: String,
    #[source]
    pub cause: Option<BoxError>,
}

impl DatabaseError {
    pub const TAG: &'static str = "DatabaseError";

    pub fn new(kind: DatabaseErrorKind, message: impl Into<String>) -> Self {
        Self {
            kind,
            constraint: None,
            message: message.into(),
            cause: None,
        }
    }

    pub fn with_constraint(mut self, constraint: impl Into<String>) -> Self {
        self.constraint = Some(constraint.into());
        self
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

/// A transient failure a use case propagates and the HTTP layer maps to 503.
#[derive(Debug, thiserror::Error)]
#[error("DatabaseUnavailable: {message}")]
pub struct DatabaseUnavailable {
    pub message: String,
    #[source]
    pub cause: Option<BoxError>,
}

impl DatabaseUnavailable {
    pub const TAG: &'static str = "DatabaseUnavailable";

    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            cause: None,
        }
    }

    pub fn message(&self) -> &str {
        &self.message
    }
}

/// A programmer error — a syntax error, a NOT NULL violation, a drifted schema, a row that does not decode.
#[derive(Debug, thiserror::Error)]
#[error("DatabaseDefect: {message}")]
pub struct DatabaseDefect {
    pub message: String,
    #[source]
    pub cause: Option<BoxError>,
}

impl DatabaseDefect {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
            cause: None,
        }
    }

    pub fn caused_by(message: impl Into<String>, cause: impl Into<BoxError>) -> Self {
        Self {
            message: message.into(),
            cause: Some(cause.into()),
        }
    }
}

/// Everything a statement can end in: the two typed outcomes, or a defect the caller must not recover from.
#[derive(Debug, thiserror::Error)]
pub enum DatabaseFailure {
    #[error(transparent)]
    Error(#[from] DatabaseError),
    #[error(transparent)]
    Unavailable(#[from] DatabaseUnavailable),
    #[error(transparent)]
    Defect(#[from] DatabaseDefect),
}

impl DatabaseFailure {
    pub fn defect(message: impl Into<String>) -> Self {
        Self::Defect(DatabaseDefect::new(message))
    }

    pub fn is_defect(&self) -> bool {
        matches!(self, Self::Defect(_))
    }
}

pub fn map_sql_error(error: tokio_postgres::Error) -> DatabaseFailure {
    let code = error.code().map(SqlState::code).map(str::to_owned);
    let message = sql_error_message(&error);
    let constraint = error
        .as_db_error()
        .and_then(|db| db.constraint())
        .map(str::to_owned);

    classify(
        code.as_deref(),
        is_connection_failure(&error),
        constraint,
        message,
        error.into(),
    )
}

pub fn map_pool_error(error: PoolError) -> DatabaseFailure {
    match error {
        PoolError::Backend(error) => map_backend_error(error),
        PoolError::Timeout(timeout) => DatabaseFailure::Unavailable(DatabaseUnavailable {
            message: format!("connection pool timed out ({timeout:?})"),
            cause: None,
        }),
        PoolError::Closed => {
            DatabaseFailure::Unavailable(DatabaseUnavailable::new("connection pool is closed"))
        }
        other => DatabaseFailure::Defect(DatabaseDefect::caused_by(other.to_string(), other)),
    }
}

pub(crate) fn classify(
    code: Option<&str>,
    connection_failure: bool,
    constraint: Option<String>,
    message: String,
    cause: BoxError,
) -> DatabaseFailure {
    match code {
        Some(UNIQUE_VIOLATION) => DatabaseFailure::Error(DatabaseError {
            kind: DatabaseErrorKind::UniqueViolation,
            constraint,
            message,
            cause: Some(cause),
        }),
        Some(FOREIGN_KEY_VIOLATION) => DatabaseFailure::Error(DatabaseError {
            kind: DatabaseErrorKind::ForeignKeyViolation,
            constraint,
            message,
            cause: Some(cause),
        }),
        Some(code) if is_transient_code(code) => {
            DatabaseFailure::Unavailable(DatabaseUnavailable {
                message,
                cause: Some(cause),
            })
        }
        None if connection_failure => DatabaseFailure::Unavailable(DatabaseUnavailable {
            message,
            cause: Some(cause),
        }),
        _ => DatabaseFailure::Defect(DatabaseDefect {
            message,
            cause: Some(cause),
        }),
    }
}

pub(crate) fn is_transient_code(code: &str) -> bool {
    TRANSIENT_CODES.contains(&code)
        || TRANSIENT_CLASSES
            .iter()
            .any(|class| code.starts_with(class))
}

fn sql_error_message(error: &tokio_postgres::Error) -> String {
    match error.as_db_error() {
        Some(db) => db.message().to_owned(),
        None => error.to_string(),
    }
}

// Without a SQLSTATE the server never answered: the socket was refused, reset or closed underneath us.
fn is_connection_failure(error: &tokio_postgres::Error) -> bool {
    error.code().is_none() && (error.is_closed() || has_io_source(error))
}

fn has_io_source(error: &(dyn StdError + 'static)) -> bool {
    let mut source = error.source();

    while let Some(current) = source {
        if current.is::<std::io::Error>() {
            return true;
        }
        source = current.source();
    }

    false
}

impl fmt::Display for DatabaseErrorKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}
