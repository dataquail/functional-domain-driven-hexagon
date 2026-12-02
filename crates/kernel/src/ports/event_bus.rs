//! `cqrs`'s bus under the name of what it carries. Outside `ddd`, behind the `application`
//! feature, so a domain port cannot name a bus.

pub use cqrs::EventBus as DomainEventBus;
