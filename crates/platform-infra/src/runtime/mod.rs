//! Seams the host process provides: background work that must outlive a response, the
//! outbound HTTP client, the Cloudflare email binding, and the system clock
//! and randomness the composition roots wire behind the kernel's `Clock` / `Crypto` ports.

mod email_binding;
mod execution_context;
mod http_client;
mod system_clock;
mod system_crypto;

pub use email_binding::{EmailBinding, EmailBindingMessage, EmailBindingRefused};
pub use execution_context::ExecutionContext;
#[cfg(not(target_arch = "wasm32"))]
pub use http_client::ReqwestHttpClient;
pub use http_client::{HttpClient, HttpClientError};
pub use system_clock::SystemClock;
pub use system_crypto::SystemCrypto;

#[cfg(test)]
mod execution_context_test;
#[cfg(test)]
mod http_client_test;
#[cfg(test)]
mod system_clock_test;
#[cfg(test)]
mod system_crypto_test;
