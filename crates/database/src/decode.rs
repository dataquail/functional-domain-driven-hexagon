use tokio_postgres::Row;
use tokio_postgres::types::FromSqlOwned;

use crate::error::{DatabaseDefect, DatabaseFailure};

/// A row's read model. A row that does not decode is drift — a defect, never a typed failure.
pub trait FromRow: Sized {
    fn from_row(row: &Row) -> Result<Self, tokio_postgres::Error>;
}

impl<A: FromSqlOwned> FromRow for (A,) {
    fn from_row(row: &Row) -> Result<Self, tokio_postgres::Error> {
        Ok((row.try_get(0)?,))
    }
}

impl<A: FromSqlOwned, B: FromSqlOwned> FromRow for (A, B) {
    fn from_row(row: &Row) -> Result<Self, tokio_postgres::Error> {
        Ok((row.try_get(0)?, row.try_get(1)?))
    }
}

pub(crate) fn decode<R: FromRow>(row: &Row) -> Result<R, DatabaseFailure> {
    R::from_row(row).map_err(|error| {
        DatabaseFailure::Defect(DatabaseDefect::caused_by(
            format!(
                "row does not decode as {}: {error}",
                std::any::type_name::<R>()
            ),
            error,
        ))
    })
}

pub(crate) fn decode_all<R: FromRow>(rows: &[Row]) -> Result<Vec<R>, DatabaseFailure> {
    rows.iter().map(decode).collect()
}

pub(crate) fn decode_first<R: FromRow>(rows: &[Row]) -> Result<Option<R>, DatabaseFailure> {
    rows.first().map(decode).transpose()
}

pub(crate) fn decode_exactly_one<R: FromRow>(rows: &[Row]) -> Result<R, DatabaseFailure> {
    decode_first(rows)?.ok_or_else(|| DatabaseFailure::defect(EXPECTED_ONE_ROW))
}

pub(crate) const EXPECTED_ONE_ROW: &str = "[Database.row] expected one row, got none";
