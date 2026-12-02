use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::{InsertWalletError, WalletAlreadyExistsForOrganization};
use wallet_domain::wallet::id::WalletId;
use wallet_domain::wallet::root::WalletRoot;

/// In-memory `WalletRepository` for use-case tests; each instance has its own store. Enforces the
/// one-wallet-per-organization the live table does.
#[derive(Default)]
pub struct WalletRepositoryFake {
    store: Mutex<HashMap<WalletId, WalletRoot>>,
}

impl WalletRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> std::sync::MutexGuard<'_, HashMap<WalletId, WalletRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl WalletRepository for WalletRepositoryFake {
    async fn insert_one(&self, wallet: &WalletRoot) -> Result<(), Failure<InsertWalletError>> {
        let mut store = self.store();
        if store
            .values()
            .any(|stored| stored.organization_id == wallet.organization_id)
        {
            return Err(InsertWalletError::from(WalletAlreadyExistsForOrganization {
                organization_id: wallet.organization_id,
            })
            .into());
        }
        store.insert(wallet.id, wallet.clone());
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<WalletRoot>,
    ) -> Result<Option<WalletRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|wallet| spec.is_satisfied_by(wallet))
            .cloned())
    }
}
