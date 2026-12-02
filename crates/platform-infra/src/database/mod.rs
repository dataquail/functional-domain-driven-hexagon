//! The SQL half of the unit of work, the persistence error translation, and spec-to-SQL.

mod criteria_to_sql;
mod transaction_driver_live;
mod translate_database_errors;

pub use criteria_to_sql::{
    ColumnMap, SqlValue, UnmappedCriteriaField, WhereFragment, criteria_to_where,
};
pub use transaction_driver_live::{PgScope, TransactionDriverLive};
pub use translate_database_errors::{translate_database_errors, translate_persistence_unavailable};

#[cfg(test)]
mod criteria_to_sql_test;
#[cfg(test)]
mod transaction_driver_live_integration_test;
#[cfg(test)]
mod translate_database_errors_test;
