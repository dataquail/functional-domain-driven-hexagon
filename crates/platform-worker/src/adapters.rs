//! The platform's seams, each behind a port the shared crates already declare. workers-rs marks
//! its JS handles `Send` where it can (`Env`, `Queue`, `Hyperdrive`, `Socket`); for the rest
//! (`Fetcher`, `Message`, JS futures) its safe `SendWrapper` / `SendFuture` do it, so no `unsafe`
//! is written here.

use async_trait::async_trait;
use cqrs::Envelope;
use database::{Connect, ConnectError, ConnectFuture};
use http_body_util::BodyExt;
use platform_infra::events::{DomainEventQueue, QueueMessage, send_in_batches};
use platform_infra::runtime::{IssuerTransport, IssuerTransportError};
use worker::postgres_tls::PassthroughTls;
use worker::send::{SendFuture, SendWrapper};
use worker::{
    Fetcher, Headers, Message, MessageExt, Method, Queue, QueueRetryOptionsBuilder, RequestInit,
    RequestRedirect, Socket,
};

/// One connection per call, over a socket to Hyperdrive; its `Connection` is driven on the
/// invocation's event loop.
pub struct HyperdriveConnect {
    host: String,
    port: u16,
    config: tokio_postgres::Config,
}

impl HyperdriveConnect {
    /// Hyperdrive's connection string names a host and port the Worker opens a socket to; the
    /// handshake goes over that socket in plaintext (Hyperdrive terminates TLS to the origin).
    pub fn new(config: tokio_postgres::Config) -> worker::Result<Self> {
        let host = match config.get_hosts().first() {
            Some(tokio_postgres::config::Host::Tcp(host)) => host.clone(),
            _ => return Err(worker::Error::RustError("no TCP host in APP_DB".to_owned())),
        };
        let port = config.get_ports().first().copied().unwrap_or(5432);
        Ok(Self { host, port, config })
    }
}

impl Connect for HyperdriveConnect {
    fn connect(&self) -> ConnectFuture {
        let socket = Socket::builder()
            .connect(self.host.clone(), self.port)
            .map_err(|error| ConnectError::Socket(error.to_string()));
        let config = self.config.clone();
        Box::pin(SendFuture::new(async move {
            let (client, connection) = config.connect_raw(socket?, PassthroughTls).await?;
            worker::wasm_bindgen_futures::spawn_local(async move {
                if let Err(error) = connection.await {
                    tracing::error!(%error, "the database connection failed");
                }
            });
            Ok(client)
        }))
    }
}

pub struct CloudflareDomainEventQueue {
    queue: Queue,
}

impl CloudflareDomainEventQueue {
    pub fn new(queue: Queue) -> Self {
        Self { queue }
    }
}

#[async_trait]
impl DomainEventQueue for CloudflareDomainEventQueue {
    async fn send(&self, envelopes: &[Envelope]) -> Vec<Envelope> {
        let queue = &self.queue;
        send_in_batches(envelopes, |batch| {
            SendFuture::new(async move { queue.send_batch(batch).await })
        })
        .await
    }
}

/// The identity issuer over the `IDENTITY` service binding; a redirect is returned, never followed.
pub struct ServiceBindingIssuerTransport {
    binding: SendWrapper<Fetcher>,
}

impl ServiceBindingIssuerTransport {
    pub fn new(binding: Fetcher) -> Self {
        Self {
            binding: SendWrapper::new(binding),
        }
    }
}

fn unreachable_issuer(error: impl std::fmt::Display) -> IssuerTransportError {
    IssuerTransportError {
        message: error.to_string(),
    }
}

#[async_trait]
impl IssuerTransport for ServiceBindingIssuerTransport {
    async fn fetch(
        &self,
        request: http::Request<Vec<u8>>,
    ) -> Result<http::Response<Vec<u8>>, IssuerTransportError> {
        let binding = &self.binding;
        SendFuture::new(async move {
            let (parts, body) = request.into_parts();
            let mut init = RequestInit::new();
            init.with_method(Method::from(parts.method.to_string()))
                .with_headers(Headers::from(&parts.headers))
                .with_redirect(RequestRedirect::Manual);
            if !body.is_empty() {
                init.with_body(Some(
                    worker::js_sys::Uint8Array::from(body.as_slice()).into(),
                ));
            }
            let response = binding
                .fetch(parts.uri.to_string(), Some(init))
                .await
                .map_err(unreachable_issuer)?;
            let (parts, body) = response.into_parts();
            let bytes = body.collect().await.map_err(unreachable_issuer)?.to_bytes();
            Ok(http::Response::from_parts(parts, bytes.to_vec()))
        })
        .await
    }
}

/// A queue message as the shared consumer reads it.
pub struct WorkerMessage {
    id: String,
    body: serde_json::Value,
    attempts: u32,
    message: SendWrapper<Message<serde_json::Value>>,
}

impl WorkerMessage {
    pub fn new(message: Message<serde_json::Value>) -> Self {
        Self {
            id: message.id(),
            body: message.body().clone(),
            attempts: message.attempts(),
            message: SendWrapper::new(message),
        }
    }
}

impl QueueMessage for WorkerMessage {
    fn id(&self) -> &str {
        &self.id
    }

    fn body(&self) -> &serde_json::Value {
        &self.body
    }

    fn attempts(&self) -> u32 {
        self.attempts
    }

    fn ack(&self) {
        self.message.ack();
    }

    fn retry(&self, delay_seconds: u64) {
        let delay = u32::try_from(delay_seconds).unwrap_or(u32::MAX);
        self.message.retry_with_options(
            &QueueRetryOptionsBuilder::new()
                .with_delay_seconds(delay)
                .build(),
        );
    }
}
