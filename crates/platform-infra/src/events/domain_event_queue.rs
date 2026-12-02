use async_trait::async_trait;
use cqrs::Envelope;

/// Where relayed envelopes go. Answers with the envelopes it could not hand on; their outbox rows
/// stay for the sweeper.
#[async_trait]
pub trait DomainEventQueue: Send + Sync + 'static {
    async fn send(&self, envelopes: &[Envelope]) -> Vec<Envelope>;
}
