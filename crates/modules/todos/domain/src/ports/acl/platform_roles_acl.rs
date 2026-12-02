use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

/// The role module, narrowed to the boolean the super-admin bypass needs; the role vocabulary
/// stays inside the adapter.
#[async_trait]
pub trait PlatformRoles: Send + Sync + 'static {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
