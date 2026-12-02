#![forbid(unsafe_code)]
//! The unit-of-work boundary: a re-entrant atomicity port over a host's transaction primitive,
//! and the after-commit delivery it gives `cqrs`'s event bus. See `README.md`.

mod durable;
mod errors;
mod transaction_driver;
mod unit_of_work;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use durable::{DeliveryLedger, DeliveryOutcome, DurableTransport, deliver_once};
pub use errors::{
    DriverError, EventDispatchedOutsideUnitOfWork, PersistenceUnavailable, RunError,
    TransactionFailed,
};
pub use transaction_driver::TransactionDriver;
pub use unit_of_work::{
    UnitOfWork, WithUnitOfWork, ambient_handle, in_unit_of_work, make_durable_unit_of_work,
    make_unit_of_work, with_unit_of_work,
};

#[cfg(test)]
mod durable_test;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod transaction_driver_test;
#[cfg(test)]
mod unit_of_work_test;
