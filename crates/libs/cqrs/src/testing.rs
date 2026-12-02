//! Test-only helpers, behind the `testing` feature: serializability checks, recording buses and
//! an in-memory metrics recorder.

use std::any::Any;
use std::collections::{BTreeSet, HashMap};
use std::marker::PhantomData;
use std::sync::{Arc, Mutex, PoisonError};

use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::bus::{Backend, Bus, bus_name};
use crate::event::{AnyEvent, Event};
use crate::event_bus::{EventBus, EventRecorder};
use crate::handler::HandlerResult;
use crate::message::{Group, InGroup, Message, NoFailure, Read, Side, Write};
use crate::middleware::{DispatchMeasurement, MetricsRecorder};
use cqrs_core::{Defect, Failure};

/// Representative values of a type, for round-trip checks. An uninhabited type has none.
pub trait Sample: Sized {
    fn samples() -> Vec<Self>;
}

impl Sample for () {
    fn samples() -> Vec<Self> {
        vec![()]
    }
}

impl Sample for NoFailure {
    fn samples() -> Vec<Self> {
        Vec::new()
    }
}

impl Sample for bool {
    fn samples() -> Vec<Self> {
        vec![true, false]
    }
}

impl Sample for String {
    fn samples() -> Vec<Self> {
        vec!["sample".to_owned()]
    }
}

macro_rules! sample_numbers {
    ($($number:ty),+) => {
        $(impl Sample for $number {
            fn samples() -> Vec<Self> {
                vec![0 as $number, 1 as $number]
            }
        })+
    };
}

sample_numbers!(i32, i64, u32, u64, usize, f64);

impl Sample for unit_of_work_core::PersistenceUnavailable {
    fn samples() -> Vec<Self> {
        vec![Self::new("connection refused")]
    }
}

impl<T: Sample> Sample for Option<T> {
    fn samples() -> Vec<Self> {
        let mut samples = vec![None];
        samples.extend(T::samples().into_iter().map(Some));
        samples
    }
}

impl<T: Sample> Sample for Vec<T> {
    fn samples() -> Vec<Self> {
        vec![Vec::new(), T::samples()]
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Channel {
    Payload,
    Success,
    Failure,
}

/// One channel of one message that does not survive a JSON round-trip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Incompatibility {
    pub tag: String,
    pub channel: Channel,
    pub reason: String,
}

fn round_trip<T: Serialize + DeserializeOwned>(value: &T) -> Result<(), String> {
    let encoded =
        serde_json::to_value(value).map_err(|error| format!("does not encode: {error}"))?;
    let decoded: T = serde_json::from_value(encoded.clone())
        .map_err(|error| format!("does not decode what it encoded: {error}"))?;
    let reencoded =
        serde_json::to_value(&decoded).map_err(|error| format!("does not re-encode: {error}"))?;
    if reencoded == encoded {
        Ok(())
    } else {
        Err(format!(
            "changes across a round-trip: {encoded} became {reencoded}"
        ))
    }
}

fn check_channel<T: Serialize + DeserializeOwned + Sample>(
    tag: &str,
    channel: Channel,
    problems: &mut Vec<Incompatibility>,
) {
    for sample in T::samples() {
        if let Err(reason) = round_trip(&sample) {
            problems.push(Incompatibility {
                tag: tag.to_owned(),
                channel,
                reason,
            });
            return;
        }
    }
}

/// Round-trips every sample of a message's payload, success and failure through JSON.
pub fn check_message<M>() -> Vec<Incompatibility>
where
    M: Message + Sample,
    M::Success: Sample,
    M::Failure: Sample,
{
    let mut problems = Vec::new();
    check_channel::<M>(M::TAG, Channel::Payload, &mut problems);
    check_channel::<M::Success>(M::TAG, Channel::Success, &mut problems);
    check_channel::<M::Failure>(M::TAG, Channel::Failure, &mut problems);
    problems
}

/// Round-trips every sample of an event through JSON — what an outbox row depends on.
pub fn check_event<E: Event + Sample>() -> Vec<Incompatibility> {
    let mut problems = Vec::new();
    check_channel::<E>(E::TAG, Channel::Payload, &mut problems);
    problems
}

/// Checks a whole group, and reports any message of it the check was not given.
pub struct GroupCheck<G: Group> {
    covered: BTreeSet<&'static str>,
    problems: Vec<Incompatibility>,
    group: PhantomData<fn() -> G>,
}

pub fn check_serializable<G: Group>() -> GroupCheck<G> {
    GroupCheck {
        covered: BTreeSet::new(),
        problems: Vec::new(),
        group: PhantomData,
    }
}

impl<G: Group> GroupCheck<G> {
    pub fn message<M>(mut self) -> Self
    where
        M: InGroup<G> + Sample,
        M::Success: Sample,
        M::Failure: Sample,
    {
        self.covered.insert(M::TAG);
        self.problems.extend(check_message::<M>());
        self
    }

    /// Empty means every message in the group is covered and portable.
    pub fn finish(mut self) -> Vec<Incompatibility> {
        for tag in G::TAGS {
            if !self.covered.contains(tag) {
                self.problems.push(Incompatibility {
                    tag: (*tag).to_owned(),
                    channel: Channel::Payload,
                    reason: format!("{} carries it but the check was not given it", G::NAME),
                });
            }
        }
        self.problems
    }
}

/// One dispatch a recording bus received.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedDispatch {
    pub tag: &'static str,
    pub payload: serde_json::Value,
}

#[derive(Default)]
pub(crate) struct Recorder {
    dispatched: Mutex<Vec<RecordedDispatch>>,
    responses: Mutex<HashMap<&'static str, Arc<dyn Any + Send + Sync>>>,
}

type Response<M> = Arc<dyn Fn(&M) -> HandlerResult<M> + Send + Sync>;

impl Recorder {
    pub(crate) fn answer<M: Message>(&self, message: M) -> HandlerResult<M> {
        let payload = serde_json::to_value(&message).unwrap_or(serde_json::Value::Null);
        self.dispatched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(RecordedDispatch {
                tag: M::TAG,
                payload,
            });
        let response = self
            .responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .get(M::TAG)
            .and_then(|erased| erased.downcast_ref::<Response<M>>().cloned());
        match response {
            Some(respond) => respond(&message),
            None => serde_json::from_value(serde_json::Value::Null).map_err(|_| {
                Failure::Defect(Defect::msg(format!(
                    "recording bus has no response programmed for '{}'",
                    M::TAG
                )))
            }),
        }
    }
}

/// A bus that records every dispatch and runs no handler. An unprogrammed dispatch resolves with
/// the success decoded from JSON `null` (`()` and `Option` do), else a defect.
pub struct RecordingBus<S: Side> {
    recorder: Arc<Recorder>,
    side: PhantomData<fn() -> S>,
}

pub type RecordingCommandBus = RecordingBus<Write>;
pub type RecordingQueryBus = RecordingBus<Read>;

impl<S: Side> Default for RecordingBus<S> {
    fn default() -> Self {
        Self {
            recorder: Arc::new(Recorder::default()),
            side: PhantomData,
        }
    }
}

impl<S: Side> RecordingBus<S> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bus(&self) -> Bus<S> {
        Bus::from_backend(Backend::Recording(Arc::clone(&self.recorder)))
    }

    pub fn name(&self) -> &'static str {
        bus_name(S::KIND)
    }

    pub fn all(&self) -> Vec<RecordedDispatch> {
        self.recorder
            .dispatched
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// The recorded payloads of one message type, decoded back into it.
    pub fn payloads_for<M: Message<Side = S>>(&self) -> Vec<M> {
        self.all()
            .into_iter()
            .filter(|dispatch| dispatch.tag == M::TAG)
            .filter_map(|dispatch| serde_json::from_value(dispatch.payload).ok())
            .collect()
    }

    pub fn respond<M: Message<Side = S>>(
        &self,
        respond: impl Fn(&M) -> HandlerResult<M> + Send + Sync + 'static,
    ) {
        let response: Response<M> = Arc::new(respond);
        self.recorder
            .responses
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(M::TAG, Arc::new(response));
    }
}

/// An event bus that records every dispatched event and delivers nothing.
pub struct RecordingEventBus {
    recorder: Arc<EventRecorder>,
    bus: EventBus,
}

impl Default for RecordingEventBus {
    fn default() -> Self {
        let recorder = Arc::new(EventRecorder::default());
        let bus = EventBus::builder().build_recording(Arc::clone(&recorder));
        Self { recorder, bus }
    }
}

impl RecordingEventBus {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn bus(&self) -> EventBus {
        self.bus.clone()
    }

    pub fn all(&self) -> Vec<AnyEvent> {
        self.recorder
            .published
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub fn of_type<E: Event>(&self) -> Vec<E> {
        self.all()
            .iter()
            .filter_map(|event| event.downcast_ref::<E>().cloned())
            .collect()
    }
}

/// A metrics recorder that keeps every measurement.
#[derive(Default)]
pub struct InMemoryMetrics {
    measurements: Mutex<Vec<DispatchMeasurement>>,
}

impl InMemoryMetrics {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn measurements(&self) -> Vec<DispatchMeasurement> {
        self.measurements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

impl MetricsRecorder for InMemoryMetrics {
    fn record(&self, measurement: DispatchMeasurement) {
        self.measurements
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(measurement);
    }
}
