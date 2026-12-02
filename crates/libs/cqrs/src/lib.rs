#![forbid(unsafe_code)]
//! Typed CQRS: command and query buses whose dispatch resolves with each message's declared
//! success and failure, one event bus whose subscriptions choose their consistency model,
//! dispatch middleware, boot-completeness checks and sagas. See `README.md`.

mod bus;
mod defect;
mod dispatch_table;
mod dispatcher;
mod event;
mod event_bus;
mod group_macros;
mod handler;
mod message;
mod middleware;
mod saga;
mod span_attributes;
mod unhandled_failures;

#[cfg(any(test, feature = "testing"))]
pub mod testing;

pub use bus::{Bus, BusOptions, CommandBus, QueryBus, make_command_bus, make_query_bus};
pub use defect::{Defect, DefectMessage, Failure, HandlerPanicked};
pub use dispatch_table::{
    DispatchTable, DuplicateDispatchTag, MissingHandler, UnroutableTags, WiringError,
    merge_dispatch_tables,
};
pub use dispatcher::{Dispatcher, DispatcherOptions, MistypedRoute};
pub use event::{AnyEvent, Envelope, Event, EventSpanAttributes};
pub use event_bus::{
    DeferralSink, DeliveryFailure, DuplicateSubscriptionName, EventBus, EventBusBuilder,
    EventResult, EventStream, Reaction, ReactionBoundary, UndeliverableEnvelope,
    UndeliverableReason,
};
pub use handler::{BoxHandler, Handler, HandlerResult, Registered, Routes, handler, handlers_of};
pub use message::{
    Command, Group, HandlerSet, InGroup, Message, NoFailure, Query, Read, Side, SideKind, SubsetOf,
    Write,
};
pub use middleware::{
    DISPATCH_DURATION, DISPATCH_TOTAL, Deadline, DeadlineExceeded, DispatchContext,
    DispatchMeasurement, Metrics, MetricsRecorder, Middleware, Next, Outcome, OutcomeKind, Tracing,
    deadline, metrics,
};
pub use saga::{Saga, SagaRunner};
pub use span_attributes::{AttributeValue, Attributes, SpanAttributes};
pub use unhandled_failures::{
    BroadcastUnhandledFailures, UnhandledFailure, UnhandledFailureKind, UnhandledFailures,
    make_unhandled_failures,
};

/// Re-exported for the group macros.
#[doc(hidden)]
pub use futures::future::BoxFuture;

#[cfg(test)]
mod bus_test;
#[cfg(test)]
mod dispatcher_test;
#[cfg(test)]
mod event_bus_test;
#[cfg(test)]
mod middleware_test;
#[cfg(test)]
mod saga_test;
#[cfg(test)]
mod test_fixtures;
#[cfg(test)]
mod testing_test;
