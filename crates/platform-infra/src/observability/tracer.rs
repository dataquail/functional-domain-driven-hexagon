use opentelemetry::trace::TracerProvider as _;
use opentelemetry_otlp::{Protocol, SpanExporter, WithExportConfig, WithHttpConfig};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::runtime::Tokio;
use opentelemetry_sdk::trace::SdkTracerProvider;
use opentelemetry_sdk::trace::span_processor_with_async_runtime::BatchSpanProcessor;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{EnvFilter, Layer};
use url::Url;

use crate::config::Config;

pub const SERVICE_NAME: &str = "effect-monorepo-server";

#[derive(Debug, thiserror::Error)]
pub enum TelemetryError {
    #[error("the OTLP exporter could not be built: {0}")]
    Exporter(#[from] opentelemetry_otlp::ExporterBuildError),
    #[error("a tracing subscriber is already installed: {0}")]
    AlreadyInstalled(#[from] tracing_subscriber::util::TryInitError),
}

/// A batching provider exporting to `otlp_url`, or none. Needs a multi-thread Tokio runtime;
/// stop it with [`shut_down`], never by dropping it on a worker.
pub fn tracer_provider(
    otlp_url: Option<&Url>,
    client: reqwest::Client,
) -> Result<Option<SdkTracerProvider>, TelemetryError> {
    let Some(url) = otlp_url else {
        return Ok(None);
    };
    let exporter = SpanExporter::builder()
        .with_http()
        .with_http_client(client)
        .with_protocol(Protocol::HttpJson)
        .with_endpoint(url.as_str())
        .build()?;
    let provider = SdkTracerProvider::builder()
        .with_span_processor(BatchSpanProcessor::builder(exporter, Tokio).build())
        .with_resource(Resource::builder().with_service_name(SERVICE_NAME).build())
        .build();
    Ok(Some(provider))
}

/// Flushes and stops `provider` without blocking a runtime worker (dropping one on a worker
/// deadlocks a current-thread runtime).
pub async fn shut_down(provider: SdkTracerProvider) {
    let stopped = tokio::task::spawn_blocking(move || {
        let outcome = provider.shutdown();
        drop(provider);
        outcome
    })
    .await;
    match stopped {
        Ok(Ok(())) => {}
        Ok(Err(error)) => tracing::warn!(%error, "the tracer provider did not shut down cleanly"),
        Err(error) => tracing::warn!(%error, "the tracer provider's shutdown panicked"),
    }
}

/// What `init_tracing` installed. Call [`Telemetry::shutdown`] before exit to send what is
/// still batched.
#[derive(Debug)]
pub struct Telemetry {
    provider: Option<SdkTracerProvider>,
}

impl Telemetry {
    pub fn exports_spans(&self) -> bool {
        self.provider.is_some()
    }

    /// The provider's shutdown blocks on its batch task, so it runs off the async workers.
    pub async fn shutdown(self) {
        if let Some(provider) = self.provider {
            shut_down(provider).await;
        }
    }
}

/// Installs the process-wide subscriber: `RUST_LOG` (default `info`) over JSON lines, plus the
/// OTLP layer when the config names a collector.
pub fn init_tracing(config: &Config, client: reqwest::Client) -> Result<Telemetry, TelemetryError> {
    let provider = tracer_provider(config.otlp_url.as_ref(), client)?;
    let otel = provider.as_ref().map(|provider| {
        tracing_opentelemetry::layer()
            .with_tracer(provider.tracer(SERVICE_NAME))
            .boxed()
    });
    tracing_subscriber::registry()
        .with(EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info")))
        .with(tracing_subscriber::fmt::layer().json())
        .with(otel)
        .try_init()?;
    Ok(Telemetry { provider })
}
