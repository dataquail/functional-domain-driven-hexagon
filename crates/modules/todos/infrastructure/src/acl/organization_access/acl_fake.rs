use std::collections::HashSet;

use async_trait::async_trait;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;

/// Answers `true` for exactly the (user, organization) memberships it was built with.
#[derive(Default)]
pub struct OrganizationAccessFake {
    memberships: HashSet<(UserId, OrganizationId)>,
}

impl OrganizationAccessFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_memberships(
        memberships: impl IntoIterator<Item = (UserId, OrganizationId)>,
    ) -> Self {
        Self {
            memberships: memberships.into_iter().collect(),
        }
    }
}

#[async_trait]
impl OrganizationAccess for OrganizationAccessFake {
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Ok(self.memberships.contains(&(user_id, organization_id)))
    }
}
