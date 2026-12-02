use cqrs::EventSpanAttributes;
use user_domain::user::events::{UserAddressUpdated, UserCreated, UserDeleted};

pub fn user_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
        .with(|event: &UserCreated| vec![("user.id", event.user_id.to_string().into())])
        .with(|event: &UserDeleted| vec![("user.id", event.user_id.to_string().into())])
        .with(|event: &UserAddressUpdated| vec![("user.id", event.user_id.to_string().into())])
}
