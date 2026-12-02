//! The SQL half of the unit of work, the persistence error translation, and spec-to-SQL.

mod criteria_to_sql;
mod transaction_driver_live;

pub use criteria_to_sql::{
    ColumnMap, SqlValue, UnmappedCriteriaField, WhereFragment, criteria_to_where,
};
pub use database::{translate_database_errors, translate_persistence_unavailable};
pub use transaction_driver_live::{PgScope, TransactionDriverLive};

#[cfg(test)]
mod criteria_to_sql_test;
#[cfg(test)]
mod transaction_driver_live_integration_test;
