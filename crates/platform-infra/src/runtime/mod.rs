//! Seams the host process provides: background work that must outlive a response, the
//! transport to the identity issuer, the (absent) Cloudflare email binding, and the system clock
//! and randomness the composition roots wire behind the kernel's `Clock` / `Crypto` ports.

mod email_binding;
mod execution_context;
mod issuer_transport;
mod system_clock;
mod system_crypto;

pub use email_binding::{EmailBinding, EmailBindingMessage};
pub use execution_context::ExecutionContext;
#[cfg(not(target_arch = "wasm32"))]
pub use issuer_transport::ReqwestIssuerTransport;
pub use issuer_transport::{IssuerTransport, IssuerTransportError};
pub use system_clock::SystemClock;
pub use system_crypto::SystemCrypto;

#[cfg(test)]
mod execution_context_test;
#[cfg(test)]
mod issuer_transport_test;
#[cfg(test)]
mod system_clock_test;
#[cfg(test)]
mod system_crypto_test;
