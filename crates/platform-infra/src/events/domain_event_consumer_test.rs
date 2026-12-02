use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};

use cqrs::{Defect, Event, UnhandledFailureKind, make_unhandled_failures};
use pretty_assertions::assert_eq;
use serde::{Deserialize, Serialize};
use unit_of_work::testing::{InMemoryDeliveryLedger, PassThroughUnitOfWork};

use crate::events::{
    QueueMessage, consume_domain_events, report_dead_letters, retry_delay_seconds,
};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "_tag", rename = "InvitationSent")]
struct InvitationSent {
    email: String,
}

impl Event for InvitationSent {
    const TAG: &'static str = "InvitationSent";
}

#[derive(Debug, Default, Clone, PartialEq)]
struct Outcome {
    acked: bool,
    retried_after: Option<u64>,
}

struct RecordingMessage {
    id: String,
    body: serde_json::Value,
    attempts: u32,
    outcome: Mutex<Outcome>,
}

impl RecordingMessage {
    fn new(body: serde_json::Value, attempts: u32) -> Self {
        Self {
            id: format!("message-{attempts}"),
            body,
            attempts,
            outcome: Mutex::new(Outcome::default()),
        }
    }

    fn outcome(&self) -> Outcome {
        self.outcome.lock().unwrap().clone()
    }
}

impl QueueMessage for RecordingMessage {
    fn id(&self) -> &str {
        &self.id
    }

    fn body(&self) -> &serde_json::Value {
        &self.body
    }

    fn attempts(&self) -> u32 {
        self.attempts
    }

    fn ack(&self) {
        self.outcome.lock().unwrap().acked = true;
    }

    fn retry(&self, delay_seconds: u64) {
        self.outcome.lock().unwrap().retried_after = Some(delay_seconds);
    }
}

struct Consumer {
    uow: PassThroughUnitOfWork,
    bus: cqrs::EventBus,
    ledger: InMemoryDeliveryLedger,
    runs: Arc<AtomicUsize>,
}

fn consumer(fails: bool) -> Consumer {
    let uow = PassThroughUnitOfWork::new();
    let bus = uow.event_bus();
    let runs = Arc::new(AtomicUsize::new(0));
    let counted = Arc::clone(&runs);
    bus.subscribe_after_commit("send-invitation-email", move |_: InvitationSent| {
        let counted = Arc::clone(&counted);
        async move {
            counted.fetch_add(1, Ordering::SeqCst);
            if fails {
                Err(Defect::msg("mail provider down"))
            } else {
                Ok(())
            }
        }
    })
    .unwrap();
    Consumer {
        uow,
        bus,
        ledger: InMemoryDeliveryLedger::new(),
        runs,
    }
}

fn envelope_body(consumer: &Consumer) -> serde_json::Value {
    let envelopes = consumer
        .bus
        .envelop(&[InvitationSent {
            email: "a@example.com".to_owned(),
        }
        .into()])
        .unwrap();
    serde_json::to_value(&envelopes[0]).unwrap()
}

async fn consume(consumer: &Consumer, messages: &[RecordingMessage]) {
    consume_domain_events(&consumer.bus, &consumer.uow, &consumer.ledger, messages).await;
}

#[tokio::test]
async fn acks_a_message_whose_reaction_succeeds() {
    let consumer = consumer(false);
    let message = RecordingMessage::new(envelope_body(&consumer), 1);
    consume(&consumer, std::slice::from_ref(&message)).await;
    assert_eq!(
        message.outcome(),
        Outcome {
            acked: true,
            retried_after: None
        }
    );
    assert_eq!(consumer.runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn runs_a_redelivered_envelope_once() {
    let consumer = consumer(false);
    let body = envelope_body(&consumer);
    let messages = [
        RecordingMessage::new(body.clone(), 1),
        RecordingMessage::new(body, 2),
    ];
    consume(&consumer, &messages).await;
    assert!(messages.iter().all(|message| message.outcome().acked));
    assert_eq!(consumer.runs.load(Ordering::SeqCst), 1);
}

#[tokio::test]
async fn retries_a_failed_reaction_with_a_delay_that_grows_with_each_attempt() {
    let consumer = consumer(true);
    let message = RecordingMessage::new(envelope_body(&consumer), 3);
    consume(&consumer, std::slice::from_ref(&message)).await;
    assert_eq!(
        message.outcome(),
        Outcome {
            acked: false,
            retried_after: Some(retry_delay_seconds(3))
        }
    );
}

#[tokio::test]
async fn acks_an_envelope_no_subscription_answers_since_retrying_cannot_help() {
    let consumer = consumer(false);
    let mut body = envelope_body(&consumer);
    body["handler"] = serde_json::json!("nobody");
    let message = RecordingMessage::new(body, 1);
    consume(&consumer, std::slice::from_ref(&message)).await;
    assert!(message.outcome().acked);
    assert_eq!(consumer.runs.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn drops_a_message_that_is_not_an_envelope() {
    let consumer = consumer(false);
    let message = RecordingMessage::new(serde_json::json!({ "not": "an envelope" }), 1);
    consume(&consumer, std::slice::from_ref(&message)).await;
    assert_eq!(
        message.outcome(),
        Outcome {
            acked: true,
            retried_after: None
        }
    );
}

#[test]
fn the_retry_delay_doubles_with_each_attempt_and_caps_at_fifteen_minutes() {
    let delays: Vec<u64> = [0, 1, 2, 3, 10, 20, 64]
        .into_iter()
        .map(retry_delay_seconds)
        .collect();
    assert_eq!(delays, [2, 2, 4, 8, 900, 900, 900]);
}

#[tokio::test]
async fn reports_each_dead_letter_as_an_unhandled_after_commit_failure_and_acks_it() {
    let consumer = consumer(false);
    let failures = make_unhandled_failures();
    let mut reported = failures.subscribe();
    let message = RecordingMessage::new(envelope_body(&consumer), 11);

    report_dead_letters(&*failures, std::slice::from_ref(&message));

    let failure = reported.recv().await.unwrap();
    assert_eq!(
        (
            failure.source.as_str(),
            failure.kind,
            failure.event_tag.as_deref()
        ),
        (
            "send-invitation-email",
            UnhandledFailureKind::AfterCommitHandler,
            Some("InvitationSent")
        )
    );
    assert!(message.outcome().acked);
}
