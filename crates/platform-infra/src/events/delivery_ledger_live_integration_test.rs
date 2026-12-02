use cqrs::Defect;
use pretty_assertions::assert_eq;
use unit_of_work::{DeliveryLedger, RunError, UnitOfWork};
use uuid::Uuid;

use crate::database::TransactionDriverLive;
use crate::events::DeliveryLedgerLive;
use crate::test_fixtures::emptied;

const EVENT: Uuid = Uuid::from_u128(0xcccc_0000_0000_0000_0000_0000_0000_0001);

#[tokio::test]
async fn claims_an_envelope_exactly_once_per_handler() {
    let database = emptied(&["platform.event_deliveries"]).await;
    let ledger = DeliveryLedgerLive::new(database);

    assert_eq!(ledger.claim(EVENT, "a").await, Ok(true));
    assert_eq!(ledger.claim(EVENT, "a").await, Ok(false));
    assert_eq!(ledger.claim(EVENT, "b").await, Ok(true));
}

#[tokio::test]
async fn a_claim_made_in_a_unit_of_work_that_rolls_back_is_released() {
    let database = emptied(&["platform.event_deliveries"]).await;
    let ledger = DeliveryLedgerLive::new(database.clone());
    let uow = UnitOfWork::new(TransactionDriverLive::new(database));

    let rolled_back: Result<(), RunError<Defect>> = uow
        .run(async {
            assert_eq!(ledger.claim(EVENT, "a").await, Ok(true));
            Err(Defect::msg("handler failed"))
        })
        .await;

    assert!(rolled_back.is_err());
    assert_eq!(ledger.claim(EVENT, "a").await, Ok(true));
}
