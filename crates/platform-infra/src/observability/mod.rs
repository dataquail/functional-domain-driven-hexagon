//! Tracing: a JSON log subscriber always, an OTLP/HTTP exporter only where `OTLP_URL` names a
//! collector.

mod tracer;

pub use tracer::{
    SERVICE_NAME, Telemetry, TelemetryError, init_tracing, shut_down, tracer_provider,
};

#[cfg(test)]
mod tracer_test;
