use std::collections::HashMap;
use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification, UserId};
use role_domain::ports::repositories::roles_repository::RolesRepository;
use role_domain::roles::root::RolesRoot;

/// In-memory `RolesRepository` for use-case tests. An aggregate with no roles is removed, as the
/// live repository's DELETE-then-INSERT leaves no rows for one.
#[derive(Default)]
pub struct RolesRepositoryFake {
    store: Mutex<HashMap<UserId, RolesRoot>>,
}

impl RolesRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl RolesRepository for RolesRepositoryFake {
    async fn upsert_one(&self, roles: &RolesRoot) -> Result<(), Failure<PersistenceUnavailable>> {
        let mut store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        if roles.roles.is_empty() {
            store.remove(&roles.user_id);
        } else {
            store.insert(roles.user_id, roles.clone());
        }
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<RolesRoot>,
    ) -> Result<Option<RolesRoot>, Failure<PersistenceUnavailable>> {
        let store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(store
            .values()
            .find(|roles| spec.is_satisfied_by(roles))
            .cloned())
    }
}
