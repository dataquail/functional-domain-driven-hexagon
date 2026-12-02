use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

/// The one authorization fact `/auth/me` reports, owned by the role module.
#[async_trait]
pub trait PlatformRoles: Send + Sync + 'static {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
