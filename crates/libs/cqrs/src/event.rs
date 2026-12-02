use std::any::Any;
use std::collections::HashMap;
use std::fmt;
use std::sync::Arc;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use uuid::Uuid;

use crate::span_attributes::Attributes;

/// A domain event: plain data with the tag a bus routes on. Encode the tag into the payload
/// (`#[serde(tag = "_tag", rename = "…")]`) to keep the wire shape the TS events had.
pub trait Event: Serialize + DeserializeOwned + Clone + Send + Sync + 'static {
    const TAG: &'static str;
}

type Encode = fn(&(dyn Any + Send + Sync)) -> serde_json::Result<serde_json::Value>;

/// An event of any type, as `dispatch` takes them; cheap to clone.
#[derive(Clone)]
pub struct AnyEvent {
    tag: &'static str,
    value: Arc<dyn Any + Send + Sync>,
    encode: Encode,
}

fn encode<E: Event>(value: &(dyn Any + Send + Sync)) -> serde_json::Result<serde_json::Value> {
    match value.downcast_ref::<E>() {
        Some(event) => serde_json::to_value(event),
        None => Err(serde::ser::Error::custom(format!(
            "AnyEvent tagged '{}' does not hold its event type",
            E::TAG
        ))),
    }
}

impl AnyEvent {
    pub fn new<E: Event>(event: E) -> Self {
        Self {
            tag: E::TAG,
            value: Arc::new(event),
            encode: encode::<E>,
        }
    }

    pub fn tag(&self) -> &'static str {
        self.tag
    }

    pub fn downcast_ref<E: Event>(&self) -> Option<&E> {
        self.value.downcast_ref::<E>()
    }

    pub fn is<E: Event>(&self) -> bool {
        self.downcast_ref::<E>().is_some()
    }

    pub fn to_json(&self) -> serde_json::Result<serde_json::Value> {
        (self.encode)(&*self.value)
    }
}

impl fmt::Debug for AnyEvent {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("AnyEvent").field("tag", &self.tag).finish()
    }
}

impl<E: Event> From<E> for AnyEvent {
    fn from(event: E) -> Self {
        Self::new(event)
    }
}

type EventExtractor = Arc<dyn Fn(&AnyEvent) -> Attributes + Send + Sync>;

/// Per-event span-attribute extractors. Each module declares its own; the composition root
/// merges them where the bus is built.
#[derive(Clone, Default)]
pub struct EventSpanAttributes {
    extractors: HashMap<&'static str, EventExtractor>,
}

impl EventSpanAttributes {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with<E: Event>(
        mut self,
        extract: impl Fn(&E) -> Attributes + Send + Sync + 'static,
    ) -> Self {
        let extractor: EventExtractor = Arc::new(move |event: &AnyEvent| {
            event.downcast_ref::<E>().map(&extract).unwrap_or_default()
        });
        self.extractors.insert(E::TAG, extractor);
        self
    }

    pub fn merge(mut self, other: Self) -> Self {
        self.extractors.extend(other.extractors);
        self
    }

    pub(crate) fn extract(&self, event: &AnyEvent) -> Attributes {
        self.extractors
            .get(event.tag())
            .map(|extract| extract(event))
            .unwrap_or_default()
    }
}

/// One event bound for one named after-commit subscription, in a form that survives a process
/// boundary. Every envelope of one event shares its `event_id`, so `(event_id, handler)` is what
/// makes a delivery idempotent.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Envelope {
    pub event_id: Uuid,
    pub tag: String,
    pub handler: String,
    #[serde(with = "time::serde::rfc3339")]
    pub occurred_at: OffsetDateTime,
    pub payload: serde_json::Value,
}
