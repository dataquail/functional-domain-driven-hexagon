use time::OffsetDateTime;

/// The current instant, read by a use case and passed into the pure domain.
pub trait Clock: Send + Sync + 'static {
    fn now(&self) -> OffsetDateTime;
}
