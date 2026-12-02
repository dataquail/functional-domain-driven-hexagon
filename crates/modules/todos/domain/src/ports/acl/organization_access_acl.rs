use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};

/// The organization module, asked the one question every todos policy gates on: is this caller a
/// member of the todo's organization?
#[async_trait]
pub trait OrganizationAccess: Send + Sync + 'static {
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
