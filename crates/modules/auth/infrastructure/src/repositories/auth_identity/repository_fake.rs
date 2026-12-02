use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use auth_domain::auth_identity::root::AuthIdentityRoot;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

/// In-memory `AuthIdentityRepository`, keyed by subject; seedable for sign-in tests.
#[derive(Default)]
pub struct AuthIdentityRepositoryFake {
    store: Mutex<HashMap<String, AuthIdentityRoot>>,
}

impl AuthIdentityRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_identities(seed: impl IntoIterator<Item = AuthIdentityRoot>) -> Self {
        Self {
            store: Mutex::new(
                seed.into_iter()
                    .map(|identity| (identity.subject.clone(), identity))
                    .collect(),
            ),
        }
    }

    fn store(&self) -> MutexGuard<'_, HashMap<String, AuthIdentityRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl AuthIdentityRepository for AuthIdentityRepositoryFake {
    async fn find_one(
        &self,
        spec: &Specification<AuthIdentityRoot>,
    ) -> Result<Option<AuthIdentityRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|identity| spec.is_satisfied_by(identity))
            .cloned())
    }

    async fn insert_one(
        &self,
        identity: &AuthIdentityRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store()
            .insert(identity.subject.clone(), identity.clone());
        Ok(())
    }
}
