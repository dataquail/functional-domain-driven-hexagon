use std::collections::HashSet;

use async_trait::async_trait;
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};

/// Answers from the relations it was seeded with. Admins are not implicitly members: seed both
/// when a test needs both, so the read/mutate split stays honest.
#[derive(Default)]
pub struct OrganizationAccessFake {
    members: HashSet<(UserId, OrganizationId)>,
    admins: HashSet<(UserId, OrganizationId)>,
}

impl OrganizationAccessFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_member(mut self, user_id: UserId, organization_id: OrganizationId) -> Self {
        self.members.insert((user_id, organization_id));
        self
    }

    pub fn with_admin(mut self, user_id: UserId, organization_id: OrganizationId) -> Self {
        self.admins.insert((user_id, organization_id));
        self
    }
}

#[async_trait]
impl OrganizationAccess for OrganizationAccessFake {
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Ok(self.members.contains(&(user_id, organization_id)))
    }

    async fn is_admin(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        Ok(self.admins.contains(&(user_id, organization_id)))
    }
}
