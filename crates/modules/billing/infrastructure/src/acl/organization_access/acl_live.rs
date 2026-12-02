use async_trait::async_trait;
use billing_domain::ports::acl::organization_access_acl::OrganizationAccess;
use billing_imports::organization_access_queries::{
    FindMembershipQuery, FindUserOrganizationRolesQuery, OrganizationAccessQueries,
};
use cqrs::{Dispatcher, Group, InGroup, SubsetOf};
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, UserId};

/// The organization role that confers authority over an organization's billing; deciding it
/// here keeps the organization module's role vocabulary out of billing's policies.
const BILLING_ADMIN_ROLE: &str = "admin";

/// `OrganizationAccess` over the organization module's two published policy-queries, reached
/// through its own surface.
pub struct OrganizationAccessLive<G: Group = OrganizationAccessQueries> {
    organization_queries: Dispatcher<G>,
}

impl OrganizationAccessLive {
    /// Narrows the organization module's surface to the queries it grants this module.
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
    FindUserOrganizationRolesQuery: InGroup<G>,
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

    #[tracing::instrument(name = "OrganizationAccess.isAdmin", skip_all)]
    async fn is_admin(
        &self,
        user_id: UserId,
        organization_id: OrganizationId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        let view = self
            .organization_queries
            .execute(FindUserOrganizationRolesQuery {
                user_id,
                organization_id,
            })
            .await?;
        Ok(view.roles.iter().any(|role| role == BILLING_ADMIN_ROLE))
    }
}
