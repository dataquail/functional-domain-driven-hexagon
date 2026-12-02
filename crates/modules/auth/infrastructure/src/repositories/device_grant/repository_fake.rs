use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use async_trait::async_trait;
use auth_domain::device_grant::errors::{DeviceGrantMissingError, DeviceGrantNotFound};
use auth_domain::device_grant::id::DeviceGrantId;
use auth_domain::device_grant::root::DeviceGrantRoot;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

/// In-memory `DeviceGrantRepository`; delete removes the grant, as the live one does.
#[derive(Default)]
pub struct DeviceGrantRepositoryFake {
    store: Mutex<HashMap<DeviceGrantId, DeviceGrantRoot>>,
}

impl DeviceGrantRepositoryFake {
    pub fn new() -> Self {
        Self::default()
    }

    fn store(&self) -> MutexGuard<'_, HashMap<DeviceGrantId, DeviceGrantRoot>> {
        self.store.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn missing() -> Failure<DeviceGrantMissingError> {
    DeviceGrantMissingError::from(DeviceGrantNotFound {}).into()
}

#[async_trait]
impl DeviceGrantRepository for DeviceGrantRepositoryFake {
    async fn insert_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>> {
        self.store().insert(grant.id, grant.clone());
        Ok(())
    }

    async fn find_one(
        &self,
        spec: &Specification<DeviceGrantRoot>,
    ) -> Result<Option<DeviceGrantRoot>, Failure<PersistenceUnavailable>> {
        Ok(self
            .store()
            .values()
            .find(|grant| spec.is_satisfied_by(grant))
            .cloned())
    }

    async fn update_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<DeviceGrantMissingError>> {
        let mut store = self.store();
        let stored = store.get_mut(&grant.id).ok_or_else(missing)?;
        *stored = grant.clone();
        Ok(())
    }

    async fn delete_one(&self, id: DeviceGrantId) -> Result<(), Failure<DeviceGrantMissingError>> {
        self.store().remove(&id).map(|_| ()).ok_or_else(missing)
    }
}
