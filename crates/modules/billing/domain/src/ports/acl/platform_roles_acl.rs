use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

/// The role module, asked the one question billing's super-admin bypass needs.
#[async_trait]
pub trait PlatformRoles: Send + Sync + 'static {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
