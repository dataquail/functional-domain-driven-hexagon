use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, Specification};

use crate::device_grant::errors::DeviceGrantMissingError;
use crate::device_grant::id::DeviceGrantId;
use crate::device_grant::root::DeviceGrantRoot;

/// `delete_one` consumes the grant: the row is gone.
#[async_trait]
pub trait DeviceGrantRepository: Send + Sync + 'static {
    async fn insert_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<PersistenceUnavailable>>;

    async fn find_one(
        &self,
        spec: &Specification<DeviceGrantRoot>,
    ) -> Result<Option<DeviceGrantRoot>, Failure<PersistenceUnavailable>>;

    async fn update_one(
        &self,
        grant: &DeviceGrantRoot,
    ) -> Result<(), Failure<DeviceGrantMissingError>>;

    async fn delete_one(&self, id: DeviceGrantId) -> Result<(), Failure<DeviceGrantMissingError>>;
}
