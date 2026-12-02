use std::collections::HashMap;

use async_trait::async_trait;
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use organization_domain::ports::acl::users_lookup_acl::{UserLookupView, UsersLookup};

/// Answers the views it was built with, in the order asked, omitting unknown ids.
#[derive(Default)]
pub struct UsersLookupFake {
    by_id: HashMap<UserId, UserLookupView>,
}

impl UsersLookupFake {
    pub fn new(users: impl IntoIterator<Item = UserLookupView>) -> Self {
        Self {
            by_id: users.into_iter().map(|user| (user.user_id, user)).collect(),
        }
    }
}

#[async_trait]
impl UsersLookup for UsersLookupFake {
    async fn find_by_ids(
        &self,
        ids: &[UserId],
    ) -> Result<Vec<UserLookupView>, Failure<PersistenceUnavailable>> {
        Ok(ids
            .iter()
            .filter_map(|id| self.by_id.get(id).cloned())
            .collect())
    }
}
