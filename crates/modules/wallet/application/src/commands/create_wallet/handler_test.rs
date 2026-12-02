use cqrs::testing::RecordingEventBus;
use kernel::ddd::OrganizationId;
use kernel::testing::{CryptoFake, FixedClock};
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::specification::for_organization;
use wallet_infrastructure::repositories::wallet::repository_fake::WalletRepositoryFake;

use super::command::CreateWalletCommand;
use super::handler::create_wallet_handler;

const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

struct Harness {
    wallets: WalletRepositoryFake,
    events: RecordingEventBus,
    unit_of_work: PassThroughUnitOfWork,
    clock: FixedClock,
    crypto: CryptoFake,
}

impl Harness {
    fn new() -> Self {
        Self {
            wallets: WalletRepositoryFake::new(),
            events: RecordingEventBus::new(),
            unit_of_work: PassThroughUnitOfWork::new(),
            clock: FixedClock::new(),
            crypto: CryptoFake::new(),
        }
    }

    async fn create(&self) {
        create_wallet_handler(
            &self.wallets,
            &self.events.bus(),
            &self.unit_of_work,
            &self.clock,
            &self.crypto,
            CreateWalletCommand {
                organization_id: ORGANIZATION,
            },
        )
        .await
        .unwrap();
    }

    fn tags(&self) -> Vec<String> {
        self.events
            .all()
            .iter()
            .map(|event| event.tag().to_owned())
            .collect()
    }
}

#[tokio::test]
async fn inserts_a_wallet_with_balance_0_and_dispatches_wallet_created() {
    let harness = Harness::new();

    harness.create().await;

    let stored = harness
        .wallets
        .find_one(&for_organization(ORGANIZATION))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (stored.balance, stored.organization_id),
        (0.0, ORGANIZATION)
    );
    assert_eq!(harness.tags(), vec!["WalletCreated"]);
}

#[tokio::test]
async fn is_idempotent_a_duplicate_command_is_a_no_op_and_dispatches_no_second_event() {
    let harness = Harness::new();

    harness.create().await;
    harness.create().await;

    assert_eq!(harness.tags(), vec!["WalletCreated"]);
}
