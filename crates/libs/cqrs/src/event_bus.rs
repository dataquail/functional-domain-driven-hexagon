use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::pin::Pin;
use std::sync::{Arc, Mutex, PoisonError, RwLock};
use std::task::{Context, Poll};

use futures::FutureExt;
use futures::future::BoxFuture;
use time::OffsetDateTime;
use tokio::sync::mpsc;
use tracing::Instrument;
use tracing_opentelemetry::OpenTelemetrySpanExt;
use uuid::Uuid;

use crate::defect::Defect;
use crate::event::{AnyEvent, Envelope, Event, EventSpanAttributes};
use crate::unhandled_failures::{UnhandledFailure, UnhandledFailureKind, UnhandledFailures};

/// What an event handler resolves with. A subscriber's failures are defects: no publisher
/// declares them.
pub type EventResult = Result<(), Defect>;

/// One deferred reaction, ready to run inside whatever boundary its runner chooses.
pub type Reaction = BoxFuture<'static, EventResult>;

/// Where a deferred reaction runs. A unit of work passes one that opens a fresh transaction per
/// reaction, so a reaction can never undo the work it reacted to.
pub type ReactionBoundary = Arc<dyn Fn(Reaction) -> BoxFuture<'static, EventResult> + Send + Sync>;

type ErasedEventHandler = Arc<dyn Fn(AnyEvent) -> Reaction + Send + Sync>;
type Decode = fn(serde_json::Value) -> serde_json::Result<AnyEvent>;

/// Somewhere to hold events until the boundary that produced them completes. Called before any
/// immediate handler runs; a sink with no boundary open fails the dispatch while it is whole.
pub trait DeferralSink: Send + Sync + 'static {
    fn defer<'a>(&'a self, bus: &'a EventBus, events: &'a [AnyEvent])
    -> BoxFuture<'a, EventResult>;
}

/// Two after-commit subscriptions to one event claimed the same name.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("[EventBus] more than one after-commit subscription to '{tag}' is named '{name}'")]
pub struct DuplicateSubscriptionName {
    pub tag: String,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UndeliverableReason {
    UnknownSubscription,
    UndecodablePayload,
}

impl UndeliverableReason {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::UnknownSubscription => "unknown-subscription",
            Self::UndecodablePayload => "undecodable-payload",
        }
    }
}

/// An envelope no retry can deliver.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error(
    "[EventBus] envelope {event_id} for '{tag}' → '{handler}' is undeliverable: {}",
    .reason.as_str()
)]
pub struct UndeliverableEnvelope {
    pub event_id: Uuid,
    pub tag: String,
    pub handler: String,
    pub reason: UndeliverableReason,
}

/// Why `deliver` did not run its reaction to success.
#[derive(Debug, Clone, thiserror::Error)]
pub enum DeliveryFailure {
    #[error(transparent)]
    Undeliverable(UndeliverableEnvelope),
    #[error("delivery failed: {0}")]
    Failed(Defect),
}

struct AfterCommitSubscription {
    name: String,
    handler: ErasedEventHandler,
    decode: Decode,
}

struct StreamSubscriber {
    tags: HashSet<String>,
    sender: mpsc::UnboundedSender<AnyEvent>,
}

/// Events broadcast to a `stream` subscription. Dropping it unsubscribes.
pub struct EventStream {
    receiver: mpsc::UnboundedReceiver<AnyEvent>,
}

impl EventStream {
    pub async fn next(&mut self) -> Option<AnyEvent> {
        self.receiver.recv().await
    }
}

impl futures::Stream for EventStream {
    type Item = AnyEvent;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<AnyEvent>> {
        self.receiver.poll_recv(cx)
    }
}

struct Inner {
    immediate: RwLock<HashMap<&'static str, Vec<ErasedEventHandler>>>,
    after_commit: RwLock<HashMap<&'static str, Vec<Arc<AfterCommitSubscription>>>>,
    streams: Mutex<Vec<StreamSubscriber>>,
    span_attributes: EventSpanAttributes,
    sink: Option<Arc<dyn DeferralSink>>,
    unhandled: Option<Arc<dyn UnhandledFailures>>,
    recorder: Option<Arc<EventRecorder>>,
}

/// What a recording bus keeps instead of delivering.
#[derive(Default)]
pub(crate) struct EventRecorder {
    pub(crate) published: Mutex<Vec<AnyEvent>>,
}

/// One bus, three delivery contracts, chosen at subscription: `subscribe` runs in the publisher's
/// task and its failure fails the publisher; `subscribe_after_commit` runs once the publisher's
/// boundary has completed, isolated; `stream` is a post-commit broadcast, never awaited.
#[derive(Clone)]
pub struct EventBus {
    inner: Arc<Inner>,
}

#[derive(Default)]
pub struct EventBusBuilder {
    span_attributes: EventSpanAttributes,
    sink: Option<Arc<dyn DeferralSink>>,
    unhandled: Option<Arc<dyn UnhandledFailures>>,
}

impl EventBusBuilder {
    pub fn span_attributes(mut self, span_attributes: EventSpanAttributes) -> Self {
        self.span_attributes = span_attributes;
        self
    }

    /// The sink after-commit work is deferred to. Without one, `dispatch` drains it itself.
    pub fn deferral_sink(mut self, sink: Arc<dyn DeferralSink>) -> Self {
        self.sink = Some(sink);
        self
    }

    pub fn unhandled_failures(mut self, unhandled: Arc<dyn UnhandledFailures>) -> Self {
        self.unhandled = Some(unhandled);
        self
    }

    pub fn build(self) -> EventBus {
        EventBus::from_parts(self, None)
    }

    #[cfg(any(test, feature = "testing"))]
    pub(crate) fn build_recording(self, recorder: Arc<EventRecorder>) -> EventBus {
        EventBus::from_parts(self, Some(recorder))
    }
}

fn erase<E, F, Fut>(handler: F) -> ErasedEventHandler
where
    E: Event,
    F: Fn(E) -> Fut + Send + Sync + 'static,
    Fut: Future<Output = EventResult> + Send + 'static,
{
    Arc::new(move |event: AnyEvent| -> Reaction {
        match event.downcast_ref::<E>() {
            Some(typed) => {
                let reaction = handler(typed.clone());
                Box::pin(reaction)
            }
            None => {
                let tag = event.tag();
                Box::pin(async move {
                    Err(Defect::msg(format!(
                        "event tagged '{tag}' is not the type its subscriber expects"
                    )))
                })
            }
        }
    })
}

fn decode<E: Event>(payload: serde_json::Value) -> serde_json::Result<AnyEvent> {
    serde_json::from_value::<E>(payload).map(AnyEvent::new)
}

async fn guarded(reaction: Reaction) -> EventResult {
    AssertUnwindSafe(reaction)
        .catch_unwind()
        .await
        .unwrap_or_else(|panic| Err(Defect::from_panic(panic)))
}

fn read<T>(lock: &RwLock<T>) -> std::sync::RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

fn write<T>(lock: &RwLock<T>) -> std::sync::RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

impl EventBus {
    pub fn builder() -> EventBusBuilder {
        EventBusBuilder::default()
    }

    /// A bus with no sink, no extractors and no failure reporter.
    pub fn new() -> Self {
        Self::builder().build()
    }

    fn from_parts(builder: EventBusBuilder, recorder: Option<Arc<EventRecorder>>) -> Self {
        Self {
            inner: Arc::new(Inner {
                immediate: RwLock::new(HashMap::new()),
                after_commit: RwLock::new(HashMap::new()),
                streams: Mutex::new(Vec::new()),
                span_attributes: builder.span_attributes,
                sink: builder.sink,
                unhandled: builder.unhandled,
                recorder,
            }),
        }
    }

    /// Runs in the publisher's task, inside its boundary, in registration order.
    pub fn subscribe<E, F, Fut>(&self, handler: F)
    where
        E: Event,
        F: Fn(E) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = EventResult> + Send + 'static,
    {
        write(&self.inner.immediate)
            .entry(E::TAG)
            .or_default()
            .push(erase(handler));
    }

    /// Runs once the publisher's boundary has completed, in a boundary of its own, its failure
    /// logged and reported. `name` is the subscription's stable address: durable delivery keys
    /// envelopes and claims on it, so renaming one strands envelopes in flight.
    pub fn subscribe_after_commit<E, F, Fut>(
        &self,
        name: impl Into<String>,
        handler: F,
    ) -> Result<(), DuplicateSubscriptionName>
    where
        E: Event,
        F: Fn(E) -> Fut + Send + Sync + 'static,
        Fut: Future<Output = EventResult> + Send + 'static,
    {
        let name = name.into();
        let mut registry = write(&self.inner.after_commit);
        let subscriptions = registry.entry(E::TAG).or_default();
        if subscriptions.iter().any(|existing| existing.name == name) {
            return Err(DuplicateSubscriptionName {
                tag: E::TAG.to_owned(),
                name,
            });
        }
        subscriptions.push(Arc::new(AfterCommitSubscription {
            name,
            handler: erase(handler),
            decode: decode::<E>,
        }));
        Ok(())
    }

    /// Subscribes now to events of these tags. Only events broadcast while subscribed arrive.
    pub fn stream(&self, tags: &[&str]) -> EventStream {
        let (sender, receiver) = mpsc::unbounded_channel();
        self.inner
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(StreamSubscriber {
                tags: tags.iter().map(|tag| (*tag).to_owned()).collect(),
                sender,
            });
        EventStream { receiver }
    }

    /// Publishes to stream consumers only, awaiting nothing.
    pub fn broadcast(&self, events: &[AnyEvent]) {
        let mut streams = self
            .inner
            .streams
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        for event in events {
            streams.retain(|subscriber| {
                if subscriber.tags.contains(event.tag()) {
                    subscriber.sender.send(event.clone()).is_ok()
                } else {
                    !subscriber.sender.is_closed()
                }
            });
        }
    }

    /// Publishes events: hands them to the sink (if any), runs every immediate subscriber, and —
    /// with no sink — drains the after-commit ones at the end.
    pub fn dispatch(
        &self,
        events: Vec<AnyEvent>,
    ) -> impl Future<Output = EventResult> + Send + 'static {
        let bus = self.clone();
        async move {
            if let Some(recorder) = &bus.inner.recorder {
                recorder
                    .published
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .extend(events);
                return Ok(());
            }

            if let Some(sink) = &bus.inner.sink {
                sink.defer(&bus, &events).await?;
            }

            for event in &events {
                let handlers = read(&bus.inner.immediate)
                    .get(event.tag())
                    .cloned()
                    .unwrap_or_default();
                let span = tracing::info_span!(
                    "event",
                    otel.name = %format!("event.{}", event.tag()),
                    event.tag = event.tag(),
                    event.handler.count = handlers.len(),
                );
                for (key, value) in bus.inner.span_attributes.extract(event) {
                    span.set_attribute(key, value);
                }
                async {
                    for handler in &handlers {
                        guarded(handler(event.clone())).await?;
                    }
                    Ok::<(), Defect>(())
                }
                .instrument(span)
                .await?;
            }

            if bus.inner.sink.is_none() {
                bus.drain(&events, None).await;
            }
            Ok(())
        }
    }

    /// Runs everything a dispatch deferred: the broadcast, then each after-commit handler inside
    /// `boundary` (or as-is), each failure isolated and reported. Called by a sink after commit.
    pub fn drain(
        &self,
        events: &[AnyEvent],
        boundary: Option<&ReactionBoundary>,
    ) -> impl Future<Output = ()> + Send + 'static {
        self.broadcast(events);
        let bus = self.clone();
        let events = events.to_vec();
        let boundary = boundary.cloned();
        async move {
            for event in &events {
                let subscriptions = read(&bus.inner.after_commit)
                    .get(event.tag())
                    .cloned()
                    .unwrap_or_default();
                for subscription in subscriptions {
                    let reaction = guarded((subscription.handler)(event.clone()));
                    let span = tracing::info_span!(
                        "event.afterCommit",
                        otel.name = %format!("event.afterCommit.{}", event.tag()),
                        event.handler = %subscription.name,
                    );
                    let result = match &boundary {
                        Some(boundary) => {
                            guarded(boundary(Box::pin(reaction))).instrument(span).await
                        }
                        None => reaction.instrument(span).await,
                    };
                    if let Err(cause) = result {
                        bus.report_unhandled(UnhandledFailure {
                            source: subscription.name.clone(),
                            kind: UnhandledFailureKind::AfterCommitHandler,
                            event_tag: Some(event.tag().to_owned()),
                            cause,
                        });
                    }
                }
            }
        }
    }

    /// Seals events for durable delivery: one envelope per event per after-commit subscription.
    /// An event no after-commit subscription answers yields nothing.
    pub fn envelop(&self, events: &[AnyEvent]) -> Result<Vec<Envelope>, Defect> {
        let registry = read(&self.inner.after_commit);
        let mut envelopes = Vec::new();
        for event in events {
            let Some(subscriptions) = registry.get(event.tag()).filter(|subs| !subs.is_empty())
            else {
                continue;
            };
            let event_id = Uuid::now_v7();
            let occurred_at = OffsetDateTime::now_utc();
            let payload = event.to_json().map_err(Defect::new)?;
            for subscription in subscriptions {
                envelopes.push(Envelope {
                    event_id,
                    tag: event.tag().to_owned(),
                    handler: subscription.name.clone(),
                    occurred_at,
                    payload: payload.clone(),
                });
            }
        }
        Ok(envelopes)
    }

    /// Runs the one subscription an envelope is addressed to, inside `boundary`, reporting any
    /// failure exactly as `drain` does.
    pub async fn deliver<T, B, Fut>(
        &self,
        envelope: &Envelope,
        boundary: B,
    ) -> Result<T, DeliveryFailure>
    where
        B: FnOnce(Reaction) -> Fut,
        Fut: Future<Output = Result<T, Defect>>,
    {
        let span = tracing::info_span!(
            "event.deliver",
            otel.name = %format!("event.deliver.{}", envelope.tag),
            event.id = %envelope.event_id,
            event.handler = %envelope.handler,
        );
        let outcome = self
            .deliver_inner(envelope, boundary)
            .instrument(span)
            .await;
        if let Err(failure) = &outcome {
            let cause = match failure {
                DeliveryFailure::Undeliverable(undeliverable) => Defect::new(undeliverable.clone()),
                DeliveryFailure::Failed(defect) => defect.clone(),
            };
            self.report_unhandled(UnhandledFailure {
                source: envelope.handler.clone(),
                kind: UnhandledFailureKind::AfterCommitHandler,
                event_tag: Some(envelope.tag.clone()),
                cause,
            });
        }
        outcome
    }

    async fn deliver_inner<T, B, Fut>(
        &self,
        envelope: &Envelope,
        boundary: B,
    ) -> Result<T, DeliveryFailure>
    where
        B: FnOnce(Reaction) -> Fut,
        Fut: Future<Output = Result<T, Defect>>,
    {
        let undeliverable = |reason| {
            DeliveryFailure::Undeliverable(UndeliverableEnvelope {
                event_id: envelope.event_id,
                tag: envelope.tag.clone(),
                handler: envelope.handler.clone(),
                reason,
            })
        };
        let subscription = read(&self.inner.after_commit)
            .get(envelope.tag.as_str())
            .and_then(|subs| {
                subs.iter()
                    .find(|sub| sub.name == envelope.handler)
                    .cloned()
            });
        let Some(subscription) = subscription else {
            return Err(undeliverable(UndeliverableReason::UnknownSubscription));
        };
        let event = (subscription.decode)(envelope.payload.clone())
            .map_err(|_| undeliverable(UndeliverableReason::UndecodablePayload))?;
        let reaction: Reaction = Box::pin(guarded((subscription.handler)(event)));
        AssertUnwindSafe(boundary(reaction))
            .catch_unwind()
            .await
            .unwrap_or_else(|panic| Err(Defect::from_panic(panic)))
            .map_err(DeliveryFailure::Failed)
    }

    /// Logs a failure and, if a reporter is wired, reports it too.
    pub fn report_unhandled(&self, failure: UnhandledFailure) {
        tracing::error!(
            kind = failure.kind.as_str(),
            source = %failure.source,
            event_tag = failure.event_tag.as_deref().unwrap_or(""),
            cause = %failure.cause,
            "Unhandled failure in {} '{}'",
            failure.kind.as_str(),
            failure.source,
        );
        if let Some(unhandled) = &self.inner.unhandled {
            unhandled.report(failure);
        }
    }
}

impl Default for EventBus {
    fn default() -> Self {
        Self::new()
    }
}
