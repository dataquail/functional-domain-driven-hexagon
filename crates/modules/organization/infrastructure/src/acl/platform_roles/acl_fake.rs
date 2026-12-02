use std::collections::HashSet;

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;

/// Answers `true` for exactly the users it was built with.
#[derive(Default)]
pub struct PlatformRolesFake {
    super_admins: HashSet<UserId>,
}

impl PlatformRolesFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_super_admins(super_admins: impl IntoIterator<Item = UserId>) -> Self {
        Self {
            super_admins: super_admins.into_iter().collect(),
        }
    }
}

#[async_trait]
impl PlatformRoles for PlatformRolesFake {
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Ok(self.super_admins.contains(&user_id))
    }
}
