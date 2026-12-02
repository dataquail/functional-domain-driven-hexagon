use async_trait::async_trait;
use cqrs::{Dispatcher, Group, InGroup, SubsetOf};
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;
use todos_imports::organization_access_queries::{FindMembershipQuery, OrganizationAccessQueries};

/// `OrganizationAccess` over the organization module's published membership query, reached
/// through that module's own surface rather than the app-wide bus.
pub struct OrganizationAccessLive<G: Group = OrganizationAccessQueries> {
    organization_queries: Dispatcher<G>,
}

impl OrganizationAccessLive {
    /// Narrows the organization module's surface to the queries it grants its peers.
    pub fn from_organization_queries<P: Group>(organization_queries: &Dispatcher<P>) -> Self
    where
        OrganizationAccessQueries: SubsetOf<P>,
    {
        Self::new(organization_queries.subset())
    }
}

impl<G: Group> OrganizationAccessLive<G> {
    pub fn new(organization_queries: Dispatcher<G>) -> Self {
        Self {
            organization_queries,
        }
    }
}

#[async_trait]
impl<G: Group> OrganizationAccess for OrganizationAccessLive<G>
where
    FindMembershipQuery: InGroup<G>,
{
    #[tracing::instrument(name = "OrganizationAccess.isMember", skip_all)]
    async fn is_member(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        let view = self
            .organization_queries
            .execute(FindMembershipQuery {
                user_id,
                organization_id,
            })
            .await?;
        Ok(view.is_member)
    }
}
