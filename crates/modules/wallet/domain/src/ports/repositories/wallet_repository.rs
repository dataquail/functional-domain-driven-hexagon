use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::wallet::errors::InsertWalletError;
use crate::wallet::root::WalletRoot;

/// Insert the aggregate and read it back by a specification; absence is `None`. `insert_one`
/// keeps `WalletAlreadyExistsForOrganization`: one wallet per organization is the create
/// handler's idempotency guard.
#[async_trait]
pub trait WalletRepository: Send + Sync + 'static {
    async fn insert_one(&self, wallet: &WalletRoot) -> Result<(), Failure<InsertWalletError>>;

    async fn find_one(
        &self,
        spec: &Specification<WalletRoot>,
    ) -> Result<Option<WalletRoot>, Failure<PersistenceUnavailable>>;
}
