use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};

/// Any member may read an organization's subscription; only an admin may take on or cancel the
/// financial commitment. Which organization role confers that authority is the adapter's call.
#[async_trait]
pub trait OrganizationAccess: Send + Sync + 'static {
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;

    async fn is_admin(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
