//! Seams the host process provides: background work that must outlive a response, the
//! transport to the identity issuer, and the (absent) Cloudflare email binding.

mod email_binding;
mod execution_context;
mod issuer_transport;

pub use email_binding::{EmailBinding, EmailBindingMessage};
pub use execution_context::ExecutionContext;
pub use issuer_transport::{IssuerTransport, IssuerTransportError, ReqwestIssuerTransport};

#[cfg(test)]
mod execution_context_test;
#[cfg(test)]
mod issuer_transport_test;
