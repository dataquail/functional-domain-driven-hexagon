use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification, UserId};
use organization_domain::organization_roles::root::OrganizationRolesRoot;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;

type Key = (UserId, OrganizationId);

/// In-memory `OrganizationRolesRepository`. Saving an aggregate with no roles removes it, as the
/// live delete-then-insert leaves no rows to reconstitute.
#[derive(Default)]
pub struct OrganizationRolesRepositoryFake {
    store: Mutex<HashMap<Key, OrganizationRolesRoot>>,
}

impl OrganizationRolesRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<Key, OrganizationRolesRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl OrganizationRolesRepository for OrganizationRolesRepositoryFake {
    async fn upsert_one(
        &self,
        organization_roles: &OrganizationRolesRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        let key = (
            organization_roles.user_id,
            organization_roles.organization_id,
        );
        let mut store = self.store();
        if organization_roles.roles.is_empty() {
            store.remove(&key);
        } else {
            store.insert(key, organization_roles.clone());
        }
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<OrganizationRolesRoot>,
    ) -> Result<Option<OrganizationRolesRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|roles| spec.is_satisfied_by(roles))
            .cloned())
    }
}
