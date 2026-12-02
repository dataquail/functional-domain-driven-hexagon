use std::collections::HashSet;
use std::sync::Arc;

use async_trait::async_trait;
use cqrs::{Defect, Envelope};
use database::{Database, SqlParam, jsonb};
use unit_of_work::DurableTransport;
use uuid::Uuid;

use crate::events::domain_event_queue::DomainEventQueue;

const COLUMNS_PER_ROW: usize = 5;

const RELAYED: &str = "UPDATE platform.event_outbox \
    SET attempts = attempts + 1, last_attempted_at = now(), relayed_at = now() \
    WHERE event_id = $1 AND handler = $2";

const NOT_RELAYED: &str = "UPDATE platform.event_outbox \
    SET attempts = attempts + 1, last_attempted_at = now(), relayed_at = NULL \
    WHERE event_id = $1 AND handler = $2";

/// The transactional outbox over `platform.event_outbox`: `enqueue` writes one row per
/// envelope in the publisher's transaction; `flush` relays them through the queue after commit
/// and records each attempt, stamping `relayed_at` on those the queue took.
pub struct OutboxTransportLive {
    database: Database,
    queue: Arc<dyn DomainEventQueue>,
}

impl OutboxTransportLive {
    pub fn new(database: Database, queue: Arc<dyn DomainEventQueue>) -> Self {
        Self { database, queue }
    }

    async fn record_attempt(&self, envelope: &Envelope, relayed: bool) -> Result<(), Defect> {
        let statement = if relayed { RELAYED } else { NOT_RELAYED };
        self.database
            .exec(statement, &[&envelope.event_id, &envelope.handler])
            .await
            .map(|_| ())
            .map_err(Defect::new)
    }
}

fn insert_statement(rows: usize) -> String {
    let values: Vec<String> = (0..rows)
        .map(|row| {
            let first = row * COLUMNS_PER_ROW + 1;
            format!(
                "(${}, ${}, ${}, ${}, ${})",
                first,
                first + 1,
                first + 2,
                first + 3,
                first + 4
            )
        })
        .collect();
    format!(
        "INSERT INTO platform.event_outbox (event_id, handler, tag, payload, occurred_at) VALUES {}",
        values.join(", ")
    )
}

#[async_trait]
impl DurableTransport for OutboxTransportLive {
    async fn enqueue(&self, envelopes: &[Envelope]) -> Result<(), Defect> {
        if envelopes.is_empty() {
            return Ok(());
        }
        let payloads = envelopes
            .iter()
            .map(|envelope| jsonb(&envelope.payload))
            .collect::<Result<Vec<_>, _>>()
            .map_err(Defect::new)?;
        let mut params: Vec<&dyn SqlParam> = Vec::with_capacity(envelopes.len() * COLUMNS_PER_ROW);
        for (envelope, payload) in envelopes.iter().zip(&payloads) {
            params.push(&envelope.event_id);
            params.push(&envelope.handler);
            params.push(&envelope.tag);
            params.push(payload);
            params.push(&envelope.occurred_at);
        }
        self.database
            .exec(&insert_statement(envelopes.len()), &params)
            .await
            .map(|_| ())
            .map_err(Defect::new)
    }

    async fn flush(&self, envelopes: &[Envelope]) -> Result<(), Defect> {
        if envelopes.is_empty() {
            return Ok(());
        }
        let unsent: HashSet<(Uuid, String)> = self
            .queue
            .send(envelopes)
            .await
            .into_iter()
            .map(|envelope| (envelope.event_id, envelope.handler))
            .collect();
        for envelope in envelopes {
            let relayed = !unsent.contains(&(envelope.event_id, envelope.handler.clone()));
            self.record_attempt(envelope, relayed).await?;
        }
        Ok(())
    }
}
