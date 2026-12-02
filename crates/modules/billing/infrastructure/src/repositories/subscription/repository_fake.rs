use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use billing_domain::ports::repositories::subscription_repository::SubscriptionRepository;
use billing_domain::subscription::errors::{
    InsertSubscriptionError, SubscriptionAlreadyExistsForOrganization,
};
use billing_domain::subscription::id::SubscriptionId;
use billing_domain::subscription::root::SubscriptionRoot;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

/// In-memory `SubscriptionRepository` for use-case tests; each instance has its own store and,
/// like the table, holds at most one subscription per organization.
#[derive(Default)]
pub struct SubscriptionRepositoryFake {
    store: Mutex<HashMap<SubscriptionId, SubscriptionRoot>>,
}

impl SubscriptionRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<SubscriptionId, SubscriptionRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[async_trait]
impl SubscriptionRepository for SubscriptionRepositoryFake {
    async fn insert_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<InsertSubscriptionError>> {
        let mut store = self.store();
        if store
            .values()
            .any(|stored| stored.organization_id == subscription.organization_id)
        {
            return Err(
                InsertSubscriptionError::from(SubscriptionAlreadyExistsForOrganization {
                    organization_id: subscription.organization_id,
                })
                .into(),
            );
        }
        store.insert(subscription.id, subscription.clone());
        Ok(())
    }

    async fn update_one(
        &self,
        subscription: &SubscriptionRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        if let Some(stored) = self.store().get_mut(&subscription.id) {
            *stored = subscription.clone();
        }
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<SubscriptionRoot>,
    ) -> Result<Option<SubscriptionRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|subscription| spec.is_satisfied_by(subscription))
            .cloned())
    }
}
