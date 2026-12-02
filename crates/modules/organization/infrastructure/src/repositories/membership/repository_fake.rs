use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification, UserId};
use organization_domain::membership::errors::{MembershipMissingError, MembershipNotFound};
use organization_domain::membership::root::MembershipRoot;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;

type Key = (UserId, OrganizationId);

/// In-memory `MembershipRepository`; idempotent on insert like the live table's key.
#[derive(Default)]
pub struct MembershipRepositoryFake {
    store: Mutex<HashMap<Key, MembershipRoot>>,
}

impl MembershipRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<Key, MembershipRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl MembershipRepository for MembershipRepositoryFake {
    async fn insert_one(
        &self,
        membership: &MembershipRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store()
            .entry((membership.user_id, membership.organization_id))
            .or_insert_with(|| membership.clone());
        Ok(())
    }

    async fn delete_one(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<(), Failure<MembershipMissingError>> {
        match self.store().remove(&(user_id, organization_id)) {
            Some(_) => Ok(()),
            None => Err(MembershipMissingError::from(MembershipNotFound {
                user_id,
                organization_id,
            })
            .into()),
        }
    }

    async fn find_one(
        &self,
        spec: &Specification<MembershipRoot>,
    ) -> Result<Option<MembershipRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|membership| spec.is_satisfied_by(membership))
            .cloned())
    }
}
