use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification};
use organization_domain::organization::errors::{OrganizationMissingError, OrganizationNotFound};
use organization_domain::organization::root::OrganizationRoot;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;

/// In-memory `OrganizationRepository` for use-case tests; each instance has its own store.
#[derive(Default)]
pub struct OrganizationRepositoryFake {
    store: Mutex<HashMap<OrganizationId, OrganizationRoot>>,
}

impl OrganizationRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<OrganizationId, OrganizationRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl OrganizationRepository for OrganizationRepositoryFake {
    async fn insert_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(organization.id, organization.clone());
        Ok(())
    }

    async fn update_one(
        &self,
        organization: &OrganizationRoot,
    ) -> Result<(), Failure<OrganizationMissingError>> {
        let mut store = self.store();
        let Some(stored) = store.get_mut(&organization.id) else {
            return Err(OrganizationMissingError::from(OrganizationNotFound {
                organization_id: organization.id,
            })
            .into());
        };
        *stored = organization.clone();
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<OrganizationRoot>,
    ) -> Result<Option<OrganizationRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|organization| spec.is_satisfied_by(organization))
            .cloned())
    }
}
