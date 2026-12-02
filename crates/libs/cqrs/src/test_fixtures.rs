use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::testing::Sample;
use crate::{
    Dispatcher, DispatcherOptions, Event, Failure, Message, NoFailure, Read, Write, handler,
    handlers_of,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Echo {
    pub subject: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("rejected {subject}")]
pub struct EchoRejected {
    pub subject: String,
}

impl Message for Echo {
    type Side = Write;
    const TAG: &'static str = "Echo";
    type Success = String;
    type Failure = EchoRejected;
}

impl Sample for Echo {
    fn samples() -> Vec<Self> {
        vec![Self {
            subject: "hello".to_owned(),
        }]
    }
}

impl Sample for EchoRejected {
    fn samples() -> Vec<Self> {
        vec![Self {
            subject: "no".to_owned(),
        }]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slow {
    pub millis: u64,
}

impl Message for Slow {
    type Side = Write;
    const TAG: &'static str = "Slow";
    type Success = ();
    type Failure = NoFailure;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Explode;

impl Message for Explode {
    type Side = Write;
    const TAG: &'static str = "Explode";
    type Success = ();
    type Failure = NoFailure;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Other;

impl Message for Other {
    type Side = Write;
    const TAG: &'static str = "Other";
    type Success = ();
    type Failure = NoFailure;
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FindThing {
    pub id: String,
}

impl Message for FindThing {
    type Side = Read;
    const TAG: &'static str = "FindThing";
    type Success = Option<String>;
    type Failure = NoFailure;
}

crate::command_group! {
    pub struct TestCommands;
    pub struct TestCommandHandlers {
        echo: Echo,
        slow: Slow,
        explode: Explode,
    }
}

crate::command_group! {
    pub struct OtherCommands;
    pub struct OtherCommandHandlers {
        other: Other,
    }
}

crate::command_group! {
    pub struct ClashingCommands;
    pub struct ClashingCommandHandlers {
        echo: Echo,
    }
}

crate::query_group! {
    pub struct TestQueries;
    pub struct TestQueryHandlers {
        find_thing: FindThing,
    }
}

crate::subset! {
    pub struct EchoOnly = TestCommands { Echo }
}

/// Flags a handler can raise: it started, and it was dropped before finishing.
#[derive(Clone, Default)]
pub struct Probe {
    pub started: Arc<Notify>,
    pub dropped: Arc<AtomicBool>,
}

impl Probe {
    pub fn was_dropped(&self) -> bool {
        self.dropped.load(Ordering::SeqCst)
    }
}

struct DropFlag(Arc<AtomicBool>, bool);

impl Drop for DropFlag {
    fn drop(&mut self) {
        if !self.1 {
            self.0.store(true, Ordering::SeqCst);
        }
    }
}

pub fn test_handlers(probe: &Probe) -> TestCommandHandlers {
    let slow_probe = probe.clone();
    TestCommandHandlers {
        echo: handler(|command: Echo| async move {
            if command.subject == "reject" {
                Err(Failure::Expected(EchoRejected {
                    subject: command.subject,
                }))
            } else {
                Ok(format!("echo:{}", command.subject))
            }
        }),
        slow: handler(move |command: Slow| {
            let probe = slow_probe.clone();
            async move {
                let mut flag = DropFlag(Arc::clone(&probe.dropped), false);
                probe.started.notify_one();
                tokio::time::sleep(Duration::from_millis(command.millis)).await;
                flag.1 = true;
                Ok(())
            }
        }),
        explode: handler(|_: Explode| async move { panic!("handler exploded") }),
    }
}

pub fn test_dispatcher(probe: &Probe) -> Dispatcher<TestCommands> {
    Dispatcher::new(handlers_of(test_handlers(probe)), DispatcherOptions::new())
}

pub fn other_dispatcher() -> Dispatcher<OtherCommands> {
    Dispatcher::new(
        handlers_of(OtherCommandHandlers {
            other: handler(|_: Other| async { Ok(()) }),
        }),
        DispatcherOptions::new(),
    )
}

pub fn query_dispatcher() -> Dispatcher<TestQueries> {
    Dispatcher::new(
        handlers_of(TestQueryHandlers {
            find_thing: handler(|query: FindThing| async move {
                Ok((query.id == "known").then(|| "thing".to_owned()))
            }),
        }),
        DispatcherOptions::new(),
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "Issued")]
pub struct Issued {
    pub id: String,
}

impl Event for Issued {
    const TAG: &'static str = "Issued";
}

impl Sample for Issued {
    fn samples() -> Vec<Self> {
        vec![Self { id: "a".to_owned() }]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "Logged")]
pub struct Logged {
    pub id: String,
}

impl Event for Logged {
    const TAG: &'static str = "Logged";
}

pub fn issued(id: &str) -> crate::AnyEvent {
    Issued { id: id.to_owned() }.into()
}

pub fn logged(id: &str) -> crate::AnyEvent {
    Logged { id: id.to_owned() }.into()
}

/// Captures every span closed on this thread as an OpenTelemetry span, the shape an exporter sees.
pub struct SpanCapture {
    exporter: opentelemetry_sdk::trace::InMemorySpanExporter,
    _provider: opentelemetry_sdk::trace::SdkTracerProvider,
    _guard: tracing::subscriber::DefaultGuard,
}

pub fn capture_spans() -> SpanCapture {
    use opentelemetry::trace::TracerProvider as _;
    use tracing_subscriber::layer::SubscriberExt as _;

    let exporter = opentelemetry_sdk::trace::InMemorySpanExporter::default();
    let provider = opentelemetry_sdk::trace::SdkTracerProvider::builder()
        .with_simple_exporter(exporter.clone())
        .build();
    let subscriber = tracing_subscriber::registry()
        .with(tracing_opentelemetry::layer().with_tracer(provider.tracer("test")));
    SpanCapture {
        exporter,
        _provider: provider,
        _guard: tracing::subscriber::set_default(subscriber),
    }
}

impl SpanCapture {
    pub fn spans(&self) -> Vec<opentelemetry_sdk::trace::SpanData> {
        self.exporter.get_finished_spans().expect("finished spans")
    }

    pub fn named(&self, name: &str) -> opentelemetry_sdk::trace::SpanData {
        self.spans()
            .into_iter()
            .find(|span| span.name == name)
            .unwrap_or_else(|| panic!("no span named {name}"))
    }
}

pub fn attribute(span: &opentelemetry_sdk::trace::SpanData, key: &str) -> Option<String> {
    span.attributes
        .iter()
        .find(|attribute| attribute.key.as_str() == key)
        .map(|attribute| attribute.value.to_string())
}
