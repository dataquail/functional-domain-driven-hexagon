use std::any::Any;
use std::sync::Arc;

use async_trait::async_trait;

use crate::errors::{DriverError, TransactionFailed};

/// The atomicity primitive a host supplies — the whole seam between this crate and a datastore.
///
/// `Handle` is the host's opaque scope (a pooled connection with an open transaction, say). The
/// unit of work keeps it ambient for the life of the scope; the host's data access reads it back
/// with [`ambient_handle`](crate::ambient_handle). Savepoints are addressed by nesting depth
/// (1 for the first nested scope), so the host derives their names.
#[async_trait]
pub trait TransactionDriver: Send + Sync + 'static {
    type Handle: Clone + Send + Sync + 'static;

    async fn begin(&self) -> Result<Self::Handle, DriverError>;
    async fn commit(&self, handle: Self::Handle) -> Result<(), DriverError>;
    async fn rollback(&self, handle: Self::Handle) -> Result<(), DriverError>;
    async fn savepoint(&self, handle: &Self::Handle, depth: usize) -> Result<(), DriverError>;
    async fn release_savepoint(
        &self,
        handle: &Self::Handle,
        depth: usize,
    ) -> Result<(), DriverError>;
    async fn rollback_to_savepoint(
        &self,
        handle: &Self::Handle,
        depth: usize,
    ) -> Result<(), DriverError>;
}

pub(crate) type ErasedHandle = Arc<dyn Any + Send + Sync>;

#[async_trait]
pub(crate) trait ErasedDriver: Send + Sync + 'static {
    async fn begin(&self) -> Result<ErasedHandle, DriverError>;
    async fn commit(&self, handle: &ErasedHandle) -> Result<(), DriverError>;
    async fn rollback(&self, handle: &ErasedHandle) -> Result<(), DriverError>;
    async fn savepoint(&self, handle: &ErasedHandle, depth: usize) -> Result<(), DriverError>;
    async fn release_savepoint(
        &self,
        handle: &ErasedHandle,
        depth: usize,
    ) -> Result<(), DriverError>;
    async fn rollback_to_savepoint(
        &self,
        handle: &ErasedHandle,
        depth: usize,
    ) -> Result<(), DriverError>;
}

pub(crate) struct Erased<D>(pub(crate) D);

fn typed<H: Clone + 'static>(handle: &ErasedHandle) -> Result<H, DriverError> {
    handle.downcast_ref::<H>().cloned().ok_or_else(|| {
        TransactionFailed::new("the open scope belongs to a different driver").into()
    })
}

#[async_trait]
impl<D: TransactionDriver> ErasedDriver for Erased<D> {
    async fn begin(&self) -> Result<ErasedHandle, DriverError> {
        let handle = self.0.begin().await?;
        Ok(Arc::new(handle))
    }

    async fn commit(&self, handle: &ErasedHandle) -> Result<(), DriverError> {
        self.0.commit(typed::<D::Handle>(handle)?).await
    }

    async fn rollback(&self, handle: &ErasedHandle) -> Result<(), DriverError> {
        self.0.rollback(typed::<D::Handle>(handle)?).await
    }

    async fn savepoint(&self, handle: &ErasedHandle, depth: usize) -> Result<(), DriverError> {
        self.0.savepoint(&typed::<D::Handle>(handle)?, depth).await
    }

    async fn release_savepoint(
        &self,
        handle: &ErasedHandle,
        depth: usize,
    ) -> Result<(), DriverError> {
        self.0
            .release_savepoint(&typed::<D::Handle>(handle)?, depth)
            .await
    }

    async fn rollback_to_savepoint(
        &self,
        handle: &ErasedHandle,
        depth: usize,
    ) -> Result<(), DriverError> {
        self.0
            .rollback_to_savepoint(&typed::<D::Handle>(handle)?, depth)
            .await
    }
}
