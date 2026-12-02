use std::any::Any;
use std::collections::HashMap;
use std::marker::PhantomData;
use std::sync::Arc;

use crate::message::{Group, InGroup, Message};

/// What a tracing backend accepts as an attribute value.
#[derive(Debug, Clone, PartialEq)]
pub enum AttributeValue {
    String(String),
    Int(i64),
    Float(f64),
    Bool(bool),
}

impl From<&str> for AttributeValue {
    fn from(value: &str) -> Self {
        Self::String(value.to_owned())
    }
}

impl From<String> for AttributeValue {
    fn from(value: String) -> Self {
        Self::String(value)
    }
}

impl From<i64> for AttributeValue {
    fn from(value: i64) -> Self {
        Self::Int(value)
    }
}

impl From<f64> for AttributeValue {
    fn from(value: f64) -> Self {
        Self::Float(value)
    }
}

impl From<bool> for AttributeValue {
    fn from(value: bool) -> Self {
        Self::Bool(value)
    }
}

impl From<AttributeValue> for opentelemetry::Value {
    fn from(value: AttributeValue) -> Self {
        match value {
            AttributeValue::String(text) => text.into(),
            AttributeValue::Int(number) => number.into(),
            AttributeValue::Float(number) => number.into(),
            AttributeValue::Bool(flag) => flag.into(),
        }
    }
}

pub type Attributes = Vec<(&'static str, AttributeValue)>;

pub(crate) type ErasedExtractor = Arc<dyn Any + Send + Sync>;
type Extractor<M> = Arc<dyn Fn(&M) -> Attributes + Send + Sync>;

/// Per-message span-attribute extractors for one group. Only fields whose author audited them as
/// non-sensitive should reach a span; a message with no extractor contributes none.
pub struct SpanAttributes<G: Group> {
    pub(crate) extractors: HashMap<&'static str, ErasedExtractor>,
    group: PhantomData<fn() -> G>,
}

impl<G: Group> Default for SpanAttributes<G> {
    fn default() -> Self {
        Self {
            extractors: HashMap::new(),
            group: PhantomData,
        }
    }
}

impl<G: Group> SpanAttributes<G> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with<M: InGroup<G>>(
        mut self,
        extract: impl Fn(&M) -> Attributes + Send + Sync + 'static,
    ) -> Self {
        let extractor: Extractor<M> = Arc::new(extract);
        self.extractors.insert(M::TAG, Arc::new(extractor));
        self
    }
}

pub(crate) fn extract<M: Message>(extractor: Option<&ErasedExtractor>, message: &M) -> Attributes {
    extractor
        .and_then(|erased| erased.downcast_ref::<Extractor<M>>())
        .map(|extract| extract(message))
        .unwrap_or_default()
}
