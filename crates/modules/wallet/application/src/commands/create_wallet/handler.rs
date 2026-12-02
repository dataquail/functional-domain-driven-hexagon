use cqrs::{AnyEvent, Failure, HandlerResult};
use kernel::ports::{Clock, Crypto, DomainEventBus};
use unit_of_work::{UnitOfWork, WithUnitOfWork};
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::InsertWalletError;
use wallet_domain::wallet::id::WalletId;
use wallet_domain::wallet::root_ops::{CreateInput, create};

use super::command::CreateWalletCommand;

/// Idempotent: a second trigger for an organization that already has a wallet is a no-op, and
/// `WalletCreated` fires only on a fresh insert. Dispatched inside the organization's transaction,
/// so the unit of work here is a savepoint and the wallet commits with the organization.
#[tracing::instrument(name = "createWalletHandler", skip_all)]
pub async fn create_wallet_handler(
    wallets: &dyn WalletRepository,
    event_bus: &DomainEventBus,
    unit_of_work: &UnitOfWork,
    clock: &dyn Clock,
    crypto: &dyn Crypto,
    command: CreateWalletCommand,
) -> HandlerResult<CreateWalletCommand> {
    async move {
        let outcome = create(CreateInput {
            id: WalletId::new(crypto.random_uuid_v4()),
            organization_id: command.organization_id,
            now: clock.now(),
        });

        let inserted = match wallets.insert_one(&outcome.wallet).await {
            Ok(()) => true,
            Err(Failure::Expected(InsertWalletError::WalletAlreadyExistsForOrganization(_))) => {
                false
            }
            Err(Failure::Expected(InsertWalletError::PersistenceUnavailable(down))) => {
                return Err(Failure::Expected(down));
            }
            Err(Failure::Defect(defect)) => return Err(Failure::Defect(defect)),
        };

        if inserted {
            event_bus
                .dispatch(outcome.events.into_iter().map(AnyEvent::new).collect())
                .await
                .map_err(Failure::Defect)?;
        }
        Ok(())
    }
    .with_unit_of_work(unit_of_work)
    .await
}
