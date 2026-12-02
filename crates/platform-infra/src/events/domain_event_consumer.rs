use cqrs::{Defect, Envelope, EventBus, UnhandledFailure, UnhandledFailureKind, UnhandledFailures};
use tracing::Instrument;
use unit_of_work::{DeliveryLedger, DeliveryOutcome, UnitOfWork, deliver_once};

const MAX_RETRY_DELAY_SECONDS: u64 = 900;

/// A dead-lettered envelope, as reported to `UnhandledFailures`.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("DeadLetteredDomainEvent: message {message_id} for {handler}")]
pub struct DeadLetteredDomainEvent {
    pub message_id: String,
    pub handler: String,
}

impl DeadLetteredDomainEvent {
    pub const TAG: &'static str = "DeadLetteredDomainEvent";
}

/// One message as a queue hands it to its consumer.
pub trait QueueMessage: Send + Sync {
    fn id(&self) -> &str;
    fn body(&self) -> &serde_json::Value;
    fn attempts(&self) -> u32;
    fn ack(&self);
    fn retry(&self, delay_seconds: u64);
}

/// Doubles with each attempt, capped at fifteen minutes.
pub fn retry_delay_seconds(attempts: u32) -> u64 {
    2u64.checked_pow(attempts.max(1))
        .unwrap_or(MAX_RETRY_DELAY_SECONDS)
        .min(MAX_RETRY_DELAY_SECONDS)
}

fn decode_envelope(body: &serde_json::Value) -> Option<Envelope> {
    serde_json::from_value(body.clone()).ok()
}

async fn consume_one(
    bus: &EventBus,
    unit_of_work: &UnitOfWork,
    ledger: &dyn DeliveryLedger,
    message: &dyn QueueMessage,
) {
    let Some(envelope) = decode_envelope(message.body()) else {
        tracing::error!(
            "[domain-events] message {} is not an envelope; dropped",
            message.id()
        );
        message.ack();
        return;
    };
    match deliver_once(bus, unit_of_work, ledger, &envelope).await {
        DeliveryOutcome::Failed(_) => message.retry(retry_delay_seconds(message.attempts())),
        DeliveryOutcome::Delivered
        | DeliveryOutcome::AlreadyDelivered
        | DeliveryOutcome::UnknownSubscription
        | DeliveryOutcome::UndecodablePayload => message.ack(),
    }
}

/// Delivers each message once; a failed reaction is retried with a growing delay, and one no
/// retry can help (not an envelope, no such subscription) is acked.
pub async fn consume_domain_events<M: QueueMessage>(
    bus: &EventBus,
    unit_of_work: &UnitOfWork,
    ledger: &dyn DeliveryLedger,
    messages: &[M],
) {
    for message in messages {
        let span = tracing::info_span!("DomainEventConsumer.consume");
        consume_one(bus, unit_of_work, ledger, message)
            .instrument(span)
            .await;
    }
}

/// Reports each dead letter as an unhandled after-commit failure, then acks it.
pub fn report_dead_letters<M: QueueMessage>(failures: &dyn UnhandledFailures, messages: &[M]) {
    for message in messages {
        let _span = tracing::info_span!("DomainEventConsumer.deadLetter").entered();
        let envelope = decode_envelope(message.body());
        let handler = envelope
            .as_ref()
            .map_or_else(|| "unknown".to_owned(), |envelope| envelope.handler.clone());
        tracing::error!(message_id = message.id(), handler = %handler, "[domain-events] dead-lettered");
        failures.report(UnhandledFailure {
            source: handler.clone(),
            kind: UnhandledFailureKind::AfterCommitHandler,
            event_tag: envelope.map(|envelope| envelope.tag),
            cause: Defect::new(DeadLetteredDomainEvent {
                message_id: message.id().to_owned(),
                handler,
            }),
        });
        message.ack();
    }
}
