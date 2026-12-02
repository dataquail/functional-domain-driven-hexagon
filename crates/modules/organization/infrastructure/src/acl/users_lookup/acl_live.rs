use async_trait::async_trait;
use cqrs::{Dispatcher, Group, InGroup, SubsetOf};
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use organization_domain::ports::acl::users_lookup_acl::{UserLookupView, UsersLookup};
use organization_imports::user_access_queries::{FindUsersByIdsQuery, UserAccessQueries};

/// `UsersLookup` over the user module's published batch lookup, keeping only what this module
/// may see of a user: the id and the email.
pub struct UsersLookupLive<G: Group = UserAccessQueries> {
    user_queries: Dispatcher<G>,
}

impl UsersLookupLive {
    /// Narrows the user module's surface to the one query it grants this module.
    pub fn from_user_queries<P: Group>(user_queries: &Dispatcher<P>) -> Self
    where
        UserAccessQueries: SubsetOf<P>,
    {
        Self::new(user_queries.subset())
    }
}

impl<G: Group> UsersLookupLive<G> {
    pub fn new(user_queries: Dispatcher<G>) -> Self {
        Self { user_queries }
    }
}

#[async_trait]
impl<G: Group> UsersLookup for UsersLookupLive<G>
where
    FindUsersByIdsQuery: InGroup<G>,
{
    #[tracing::instrument(name = "UsersLookup.findByIds", skip_all)]
    async fn find_by_ids(
        &self,
        ids: &[UserId],
    ) -> Result<Vec<UserLookupView>, Failure<PersistenceUnavailable>> {
        let users = self
            .user_queries
            .execute(FindUsersByIdsQuery { ids: ids.to_vec() })
            .await?;
        Ok(users
            .into_iter()
            .map(|user| UserLookupView {
                user_id: user.id,
                email: user.email,
            })
            .collect())
    }
}
