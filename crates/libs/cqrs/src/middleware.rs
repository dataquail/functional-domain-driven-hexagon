use std::any::Any;
use std::sync::Arc;
use std::time::{Duration, Instant};

use futures::future::BoxFuture;
use tracing::Instrument;
use tracing_opentelemetry::OpenTelemetrySpanExt;

use crate::defect::Defect;
use crate::message::SideKind;
use crate::span_attributes::Attributes;

pub(crate) type ErasedValue = Box<dyn Any + Send>;

pub(crate) enum OutcomeInner {
    Success(ErasedValue),
    Expected(ErasedValue),
    Defect(Defect),
}

/// How a dispatch ended, opaque to a middleware: it can observe the kind and raise a defect, but
/// it cannot produce a success or a declared failure, so it cannot change a message's channels.
pub struct Outcome(pub(crate) OutcomeInner);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum OutcomeKind {
    Success,
    Failure,
    Defect,
}

impl OutcomeKind {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Success => "success",
            Self::Failure => "failure",
            Self::Defect => "defect",
        }
    }
}

impl Outcome {
    pub fn defect(defect: Defect) -> Self {
        Self(OutcomeInner::Defect(defect))
    }

    pub fn kind(&self) -> OutcomeKind {
        match self.0 {
            OutcomeInner::Success(_) => OutcomeKind::Success,
            OutcomeInner::Expected(_) => OutcomeKind::Failure,
            OutcomeInner::Defect(_) => OutcomeKind::Defect,
        }
    }

    pub fn as_defect(&self) -> Option<&Defect> {
        match &self.0 {
            OutcomeInner::Defect(defect) => Some(defect),
            OutcomeInner::Success(_) | OutcomeInner::Expected(_) => None,
        }
    }
}

/// What a middleware knows about the message it wraps.
#[derive(Debug, Clone)]
pub struct DispatchContext {
    pub tag: &'static str,
    pub side: SideKind,
    pub attributes: Attributes,
}

/// Behaviour applied once around every dispatch. Applied in the order given, outermost first.
pub trait Middleware: Send + Sync + 'static {
    fn handle<'a>(&'a self, context: &'a DispatchContext, next: Next<'a>)
    -> BoxFuture<'a, Outcome>;
}

pub(crate) type Endpoint = Box<dyn FnOnce() -> BoxFuture<'static, Outcome> + Send>;

/// The rest of the chain. Running it is the only way a middleware reaches the handler.
pub struct Next<'a> {
    pub(crate) chain: &'a [Arc<dyn Middleware>],
    pub(crate) context: &'a DispatchContext,
    pub(crate) endpoint: Endpoint,
}

impl<'a> Next<'a> {
    pub fn run(self) -> BoxFuture<'a, Outcome> {
        match self.chain.split_first() {
            Some((outermost, rest)) => outermost.handle(
                self.context,
                Next {
                    chain: rest,
                    context: self.context,
                    endpoint: self.endpoint,
                },
            ),
            None => (self.endpoint)(),
        }
    }
}

/// Opens one span per dispatch, `command.<Tag>` / `query.<Tag>` (as `otel.name`), carrying the
/// tag and the message's extracted attributes. Installed by default, outermost.
#[derive(Debug, Clone, Copy, Default)]
pub struct Tracing;

pub fn tracing() -> Arc<dyn Middleware> {
    Arc::new(Tracing)
}

impl Middleware for Tracing {
    fn handle<'a>(
        &'a self,
        context: &'a DispatchContext,
        next: Next<'a>,
    ) -> BoxFuture<'a, Outcome> {
        let name = format!("{}.{}", context.side, context.tag);
        let span = match context.side {
            SideKind::Command => {
                tracing::info_span!("command", otel.name = %name, command.tag = context.tag)
            }
            SideKind::Query => {
                tracing::info_span!("query", otel.name = %name, query.tag = context.tag)
            }
        };
        for (key, value) in &context.attributes {
            span.set_attribute(*key, value.clone());
        }
        Box::pin(next.run().instrument(span))
    }
}

/// A dispatch outlived its deadline. A defect: no message declares it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{side} '{tag}' outlived its {after} deadline")]
pub struct DeadlineExceeded {
    pub tag: String,
    pub side: String,
    pub after: String,
}

/// Gives every dispatch a time limit; expiry drops (and so cancels) the handler and raises
/// [`DeadlineExceeded`]. Opt-in.
#[derive(Debug, Clone, Copy)]
pub struct Deadline(pub Duration);

pub fn deadline(limit: Duration) -> Arc<dyn Middleware> {
    Arc::new(Deadline(limit))
}

impl Middleware for Deadline {
    fn handle<'a>(
        &'a self,
        context: &'a DispatchContext,
        next: Next<'a>,
    ) -> BoxFuture<'a, Outcome> {
        let limit = self.0;
        Box::pin(async move {
            match tokio::time::timeout(limit, next.run()).await {
                Ok(outcome) => outcome,
                Err(_) => Outcome::defect(Defect::new(DeadlineExceeded {
                    tag: context.tag.to_owned(),
                    side: context.side.to_string(),
                    after: format!("{}ms", limit.as_millis()),
                })),
            }
        })
    }
}

/// The counter a recorder should write each dispatch to, by tag, side and outcome.
pub const DISPATCH_TOTAL: &str = "cqrs_dispatch_total";
/// The duration histogram a recorder should write each dispatch to, by tag and side.
pub const DISPATCH_DURATION: &str = "cqrs_dispatch_duration";

/// One finished dispatch, as [`metrics`] reports it.
#[derive(Debug, Clone, PartialEq)]
pub struct DispatchMeasurement {
    pub tag: &'static str,
    pub side: SideKind,
    pub outcome: OutcomeKind,
    pub elapsed: Duration,
}

/// Where [`metrics`] writes. The host adapts it to its metrics backend; nothing global is assumed.
pub trait MetricsRecorder: Send + Sync + 'static {
    fn record(&self, measurement: DispatchMeasurement);
}

/// Counts and times every dispatch, successes and failures alike. Opt-in.
pub struct Metrics(Arc<dyn MetricsRecorder>);

pub fn metrics(recorder: Arc<dyn MetricsRecorder>) -> Arc<dyn Middleware> {
    Arc::new(Metrics(recorder))
}

impl Middleware for Metrics {
    fn handle<'a>(
        &'a self,
        context: &'a DispatchContext,
        next: Next<'a>,
    ) -> BoxFuture<'a, Outcome> {
        Box::pin(async move {
            let started = Instant::now();
            let outcome = next.run().await;
            self.0.record(DispatchMeasurement {
                tag: context.tag,
                side: context.side,
                outcome: outcome.kind(),
                elapsed: started.elapsed(),
            });
            outcome
        })
    }
}
