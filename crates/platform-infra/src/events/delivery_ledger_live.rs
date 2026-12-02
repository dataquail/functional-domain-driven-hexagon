use async_trait::async_trait;
use database::Database;
use unit_of_work::{DeliveryLedger, PersistenceUnavailable};
use uuid::Uuid;

const CLAIM: &str = "INSERT INTO platform.event_deliveries (event_id, handler) \
    VALUES ($1, $2) ON CONFLICT DO NOTHING RETURNING event_id";

/// Claims over `platform.event_deliveries`, in the delivering unit of work's transaction.
#[derive(Clone)]
pub struct DeliveryLedgerLive {
    database: Database,
}

impl DeliveryLedgerLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl DeliveryLedger for DeliveryLedgerLive {
    // The port has no defect channel; `deliver_once` turns any error here into the delivery's
    // defect, so a permanent failure is carried with its message and ends the same way.
    async fn claim(&self, event_id: Uuid, handler: &str) -> Result<bool, PersistenceUnavailable> {
        self.database
            .rows::<(Uuid,)>(CLAIM, &[&event_id, &handler])
            .await
            .map(|claimed| claimed.len() == 1)
            .map_err(|failure| PersistenceUnavailable::new(failure.to_string()))
    }
}
