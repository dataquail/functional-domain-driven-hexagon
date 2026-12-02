use cqrs::EventSpanAttributes;
use role_domain::roles::events::{RoleGranted, RoleRevoked};

pub fn role_event_span_attributes() -> EventSpanAttributes {
    EventSpanAttributes::new()
        .with(|event: &RoleGranted| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("role.name", event.role.as_str().into()),
            ]
        })
        .with(|event: &RoleRevoked| {
            vec![
                ("user.id", event.user_id.to_string().into()),
                ("role.name", event.role.as_str().into()),
            ]
        })
}
