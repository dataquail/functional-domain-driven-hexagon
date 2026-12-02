//! The channel a domain port fails with: its declared error, or a defect (a bug no caller
//! handles). The same types the buses resolve with, so a handler's `?` needs no conversion.

pub use cqrs_core::{Defect, DefectMessage, Failure};
