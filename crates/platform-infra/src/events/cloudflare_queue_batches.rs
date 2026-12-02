use std::future::Future;

use cqrs::Envelope;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueLimits {
    pub messages_per_batch: usize,
    pub bytes_per_batch: usize,
    pub bytes_per_message: usize,
    pub metadata_bytes_per_message: usize,
}

/// Cloudflare Queues: 100 messages and 256 KB per `sendBatch`, 128 KB per message, and about
/// 100 bytes of metadata on each message.
pub const QUEUE_LIMITS: QueueLimits = QueueLimits {
    messages_per_batch: 100,
    bytes_per_batch: 256_000,
    bytes_per_message: 128_000,
    metadata_bytes_per_message: 100,
};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct QueueBatches {
    pub batches: Vec<Vec<Envelope>>,
    pub oversized: Vec<Envelope>,
}

fn size_of(envelope: &Envelope) -> usize {
    serde_json::to_vec(envelope)
        .map_or(usize::MAX, |encoded| encoded.len())
        .saturating_add(QUEUE_LIMITS.metadata_bytes_per_message)
}

/// Splits envelopes into batches the queue accepts, setting aside any too large for one message.
pub fn to_queue_batches(envelopes: &[Envelope]) -> QueueBatches {
    let mut queued = QueueBatches::default();
    let mut current: Vec<Envelope> = Vec::new();
    let mut current_bytes = 0;

    for envelope in envelopes {
        let bytes = size_of(envelope);
        if bytes > QUEUE_LIMITS.bytes_per_message {
            queued.oversized.push(envelope.clone());
            continue;
        }
        let full = current.len() == QUEUE_LIMITS.messages_per_batch
            || current_bytes + bytes > QUEUE_LIMITS.bytes_per_batch;
        if full {
            queued.batches.push(std::mem::take(&mut current));
            current_bytes = 0;
        }
        current.push(envelope.clone());
        current_bytes += bytes;
    }
    if !current.is_empty() {
        queued.batches.push(current);
    }
    queued
}

/// Sends every batch through `send_batch` and answers what did not go: the oversized envelopes,
/// then those of each refused batch.
pub async fn send_in_batches<E, F, Fut>(envelopes: &[Envelope], mut send_batch: F) -> Vec<Envelope>
where
    E: std::fmt::Display,
    F: FnMut(Vec<Envelope>) -> Fut,
    Fut: Future<Output = Result<(), E>>,
{
    let QueueBatches { batches, oversized } = to_queue_batches(envelopes);
    if !oversized.is_empty() {
        tracing::error!(
            "[domain-events] {} envelope(s) exceed the queue's message size and stay in the outbox",
            oversized.len()
        );
    }
    let mut unsent = oversized;
    for batch in batches {
        if let Err(error) = send_batch(batch.clone()).await {
            tracing::error!(%error, "[domain-events] sendBatch failed");
            unsent.extend(batch);
        }
    }
    unsent
}
