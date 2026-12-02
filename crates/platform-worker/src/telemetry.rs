//! `tracing` in the Worker: every event to the console (Workers Logs once deployed), and, when an
//! invocation's `OTLP_URL` names a collector, its spans exported as OTLP/JSON over `fetch` once the
//! invocation settles — the TS server's `TracerLive`. Workers Observability covers deployed stages.

use std::fmt::Debug;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, PoisonError};

use serde_json::{Value, json};
use time::OffsetDateTime;
use tracing::field::{Field, Visit};
use tracing::span::{Attributes, Id, Record};
use tracing::{Subscriber, info};
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::{Context, SubscriberExt};
use tracing_subscriber::registry::LookupSpan;
use tracing_subscriber::util::SubscriberInitExt;
use tracing_subscriber::{Layer, Registry};
use url::Url;
use uuid::Uuid;
use worker::{Fetch, Headers, Method, RequestInit};

const SERVICE_NAME: &str = "effect-monorepo-server";

static EXPORTING: AtomicBool = AtomicBool::new(false);
static FINISHED: Mutex<Vec<Value>> = Mutex::new(Vec::new());

pub struct ConsoleWriter {
    line: Vec<u8>,
}

impl io::Write for ConsoleWriter {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        self.line.extend_from_slice(bytes);
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for ConsoleWriter {
    fn drop(&mut self) {
        let line = String::from_utf8_lossy(&self.line);
        worker::console_log!("{}", line.trim_end());
    }
}

pub struct Console;

impl<'a> MakeWriter<'a> for Console {
    type Writer = ConsoleWriter;

    fn make_writer(&'a self) -> Self::Writer {
        ConsoleWriter { line: Vec::new() }
    }
}

struct OpenSpan {
    trace_id: String,
    span_id: String,
    parent_span_id: Option<String>,
    start_unix_nanos: i128,
    attributes: Vec<(String, String)>,
}

struct FieldValues<'a>(&'a mut Vec<(String, String)>);

impl Visit for FieldValues<'_> {
    fn record_str(&mut self, field: &Field, value: &str) {
        self.0.push((field.name().to_owned(), value.to_owned()));
    }

    fn record_debug(&mut self, field: &Field, value: &dyn Debug) {
        self.0.push((field.name().to_owned(), format!("{value:?}")));
    }
}

fn now_unix_nanos() -> i128 {
    OffsetDateTime::now_utc().unix_timestamp_nanos()
}

fn random_trace_id() -> String {
    format!("{:032x}", Uuid::new_v4().as_u128())
}

fn random_span_id() -> String {
    format!("{:016x}", Uuid::new_v4().as_u64_pair().0)
}

/// Records spans only while an invocation exports, so a stage without `OTLP_URL` pays nothing.
struct OtlpLayer;

impl<S: Subscriber + for<'a> LookupSpan<'a>> Layer<S> for OtlpLayer {
    fn on_new_span(&self, attributes: &Attributes<'_>, id: &Id, ctx: Context<'_, S>) {
        if !EXPORTING.load(Ordering::Relaxed) {
            return;
        }
        let Some(span) = ctx.span(id) else {
            return;
        };
        let parent = span.parent().and_then(|parent| {
            parent
                .extensions()
                .get::<OpenSpan>()
                .map(|open| (open.trace_id.clone(), open.span_id.clone()))
        });
        let (trace_id, parent_span_id) = match parent {
            Some((trace_id, span_id)) => (trace_id, Some(span_id)),
            None => (random_trace_id(), None),
        };
        let mut recorded = Vec::new();
        attributes.record(&mut FieldValues(&mut recorded));
        span.extensions_mut().insert(OpenSpan {
            trace_id,
            span_id: random_span_id(),
            parent_span_id,
            start_unix_nanos: now_unix_nanos(),
            attributes: recorded,
        });
    }

    fn on_record(&self, id: &Id, values: &Record<'_>, ctx: Context<'_, S>) {
        if let Some(span) = ctx.span(id)
            && let Some(open) = span.extensions_mut().get_mut::<OpenSpan>()
        {
            values.record(&mut FieldValues(&mut open.attributes));
        }
    }

    fn on_close(&self, id: Id, ctx: Context<'_, S>) {
        let Some(span) = ctx.span(&id) else {
            return;
        };
        let Some(open) = span.extensions_mut().remove::<OpenSpan>() else {
            return;
        };
        let attributes: Vec<Value> = open
            .attributes
            .into_iter()
            .map(|(key, value)| json!({ "key": key, "value": { "stringValue": value } }))
            .collect();
        let mut exported = json!({
            "traceId": open.trace_id,
            "spanId": open.span_id,
            "name": span.name(),
            "kind": 1,
            "startTimeUnixNano": open.start_unix_nanos.to_string(),
            "endTimeUnixNano": now_unix_nanos().to_string(),
            "attributes": attributes,
            "status": {},
        });
        if let (Some(parent), Some(object)) = (open.parent_span_id, exported.as_object_mut()) {
            object.insert("parentSpanId".to_owned(), Value::String(parent));
        }
        FINISHED
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(exported);
    }
}

/// Installs the subscriber once per isolate, and a panic hook that logs before workers-rs' own
/// hook marks the instance for reinitialisation.
pub fn install() {
    let installed = Registry::default()
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(Console)
                .with_ansi(false)
                .without_time(),
        )
        .with(OtlpLayer)
        .try_init();
    if installed.is_err() {
        worker::console_log!("tracing was already installed");
    }
    let platform_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |panic| {
        tracing::error!(%panic, "a panic aborts this Worker instance and every request in flight on it");
        platform_hook(panic);
    }));
}

/// Starts recording spans for an invocation whose configuration names a collector.
pub fn begin_invocation(otlp_url: Option<&Url>) {
    EXPORTING.store(otlp_url.is_some(), Ordering::Relaxed);
}

/// Sends every span finished so far to `otlp_url` in one OTLP/JSON request.
pub async fn flush(otlp_url: Url) {
    let spans = std::mem::take(&mut *FINISHED.lock().unwrap_or_else(PoisonError::into_inner));
    if spans.is_empty() {
        return;
    }
    let body = json!({
        "resourceSpans": [{
            "resource": { "attributes": [
                { "key": "service.name", "value": { "stringValue": SERVICE_NAME } }
            ] },
            "scopeSpans": [{ "scope": { "name": "platform-worker" }, "spans": spans }],
        }],
    });
    let headers = Headers::new();
    if headers.set("content-type", "application/json").is_err() {
        return;
    }
    let mut init = RequestInit::new();
    init.with_method(Method::Post)
        .with_headers(headers)
        .with_body(Some(body.to_string().into()));
    let sent = match worker::Request::new_with_init(otlp_url.as_str(), &init) {
        Ok(request) => Fetch::Request(request).send().await.map(|_| ()),
        Err(error) => Err(error),
    };
    if let Err(error) = sent {
        info!(%error, "[otlp] the collector did not take the spans");
    }
}
