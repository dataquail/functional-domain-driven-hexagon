use std::collections::{HashMap, HashSet};

use async_trait::async_trait;
use auth_domain::ports::acl::user_provisioning_acl::{
    ProvisionError, UserProvisioning, UserProvisioningConflict,
};
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use uuid::Uuid;

/// The id every provision mints unless a test names another.
pub const PROVISIONED_USER: UserId =
    UserId::new(Uuid::from_u128(0x9999_9999_9999_9999_9999_9999_9999_9999));

/// In-memory `UserProvisioning`: `provision` mints one fixed id and refuses an email in
/// `conflicts` or `existing`; `find_by_email` answers from `existing`.
pub struct UserProvisioningFake {
    conflicts: HashSet<String>,
    existing: HashMap<String, UserId>,
    provisioned: UserId,
}

impl Default for UserProvisioningFake {
    fn default() -> Self {
        Self {
            conflicts: HashSet::new(),
            existing: HashMap::new(),
            provisioned: PROVISIONED_USER,
        }
    }
}

impl UserProvisioningFake {
    pub fn new() -> Self {
        Self::default()
    }

    #[must_use]
    pub fn provisioning(mut self, user_id: UserId) -> Self {
        self.provisioned = user_id;
        self
    }

    #[must_use]
    pub fn conflicting(mut self, email: &str) -> Self {
        self.conflicts.insert(email.to_owned());
        self
    }

    #[must_use]
    pub fn existing(mut self, email: &str, user_id: UserId) -> Self {
        self.existing.insert(email.to_owned(), user_id);
        self
    }
}

#[async_trait]
impl UserProvisioning for UserProvisioningFake {
    async fn provision(&self, email: &str) -> Result<UserId, Failure<ProvisionError>> {
        if self.conflicts.contains(email) || self.existing.contains_key(email) {
            return Err(Failure::Expected(ProvisionError::UserProvisioningConflict(
                UserProvisioningConflict {
                    email: email.to_owned(),
                },
            )));
        }
        Ok(self.provisioned)
    }

    async fn find_by_email(
        &self,
        email: &str,
    ) -> Result<Option<UserId>, Failure<PersistenceUnavailable>> {
        Ok(self.existing.get(email).copied())
    }
}
