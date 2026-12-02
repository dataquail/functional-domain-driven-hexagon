use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

/// The role module, asked one question: the policies' super-admin bypass and the rule that a
/// super-admin neither owns nor joins an organization both need only the boolean.
#[async_trait]
pub trait PlatformRoles: Send + Sync + 'static {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>>;
}
