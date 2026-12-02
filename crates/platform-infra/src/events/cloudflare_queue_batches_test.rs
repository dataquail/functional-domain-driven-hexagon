use std::sync::Mutex;

use cqrs::Envelope;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use crate::events::{QUEUE_LIMITS, send_in_batches, to_queue_batches};

fn envelope(index: u128, payload_bytes: usize) -> Envelope {
    Envelope {
        event_id: Uuid::from_u128(index),
        tag: "InvitationSent".to_owned(),
        handler: "send-invitation-email".to_owned(),
        occurred_at: datetime!(2026-10-11 00:00:00 UTC),
        payload: serde_json::json!({ "padding": "x".repeat(payload_bytes) }),
    }
}

fn envelopes(count: u128, payload_bytes: usize) -> Vec<Envelope> {
    (0..count)
        .map(|index| envelope(index, payload_bytes))
        .collect()
}

fn lengths(batches: &[Vec<Envelope>]) -> Vec<usize> {
    batches.iter().map(Vec::len).collect()
}

#[test]
fn splits_at_the_per_batch_message_count() {
    assert_eq!(
        lengths(&to_queue_batches(&envelopes(250, 10)).batches),
        [100, 100, 50]
    );
}

#[test]
fn splits_before_a_batch_would_pass_its_byte_limit() {
    assert_eq!(
        lengths(&to_queue_batches(&envelopes(5, 60_000)).batches),
        [4, 1]
    );
}

#[test]
fn sets_aside_an_envelope_larger_than_one_message_may_be() {
    let too_large = envelope(1, QUEUE_LIMITS.bytes_per_message);
    let queued = to_queue_batches(&[envelope(0, 10), too_large.clone(), envelope(2, 10)]);
    assert_eq!(queued.oversized, [too_large]);
    assert_eq!(queued.batches, [vec![envelope(0, 10), envelope(2, 10)]]);
}

#[tokio::test]
async fn sends_every_envelope_and_reports_none_unsent() {
    let sent = Mutex::new(Vec::new());
    let unsent = send_in_batches(&envelopes(3, 10), |batch| {
        sent.lock().unwrap().extend(batch);
        async { Ok::<(), String>(()) }
    })
    .await;
    assert_eq!(unsent, []);
    assert_eq!(*sent.lock().unwrap(), envelopes(3, 10));
}

#[tokio::test]
async fn reports_the_envelopes_of_a_refused_batch_as_unsent() {
    let mut calls = 0;
    let unsent = send_in_batches(&envelopes(150, 10), |_| {
        calls += 1;
        let refused = calls == 2;
        async move {
            if refused {
                Err("Too Many Requests".to_owned())
            } else {
                Ok(())
            }
        }
    })
    .await;
    assert_eq!(unsent, envelopes(150, 10)[100..]);
}

#[tokio::test]
async fn reports_an_oversized_envelope_as_unsent_without_sending_it() {
    let too_large = envelope(1, QUEUE_LIMITS.bytes_per_message);
    let mut calls = 0;
    let unsent = send_in_batches(std::slice::from_ref(&too_large), |_| {
        calls += 1;
        async { Ok::<(), String>(()) }
    })
    .await;
    assert_eq!(unsent, [too_large]);
    assert_eq!(calls, 0);
}
