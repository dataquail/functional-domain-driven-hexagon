use cqrs::EventSpanAttributes;

/// Auth publishes no domain events.
pub fn auth_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
}
