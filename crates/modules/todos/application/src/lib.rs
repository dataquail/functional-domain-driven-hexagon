#![forbid(unsafe_code)]
//! The todos module's use cases: create, update, complete and delete a todo, the read models over
//! them, and the policies that guard them.

pub mod commands;
pub mod policies;
pub mod queries;
