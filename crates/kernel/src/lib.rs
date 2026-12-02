#![forbid(unsafe_code)]
//! The shared kernel of the server (`globals/application`): what a domain crate may name, plus
//! the application-tier ports. See `README.md`.

pub mod ddd;
pub mod ports;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

#[cfg(test)]
mod ready_executor;
