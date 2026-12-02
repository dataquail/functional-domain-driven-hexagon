use async_trait::async_trait;
use cqrs::{Dispatcher, Group, InGroup, SubsetOf};
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_imports::role_access_queries::{FindUserRolesQuery, RoleAccessQueries};

const SUPER_ADMIN: &str = "super_admin";

/// `PlatformRoles` over the role module's published query, reached through its own surface.
pub struct PlatformRolesLive<G: Group = RoleAccessQueries> {
    role_queries: Dispatcher<G>,
}

impl PlatformRolesLive {
    /// Narrows the role module's surface to the one query it grants this module.
    pub fn from_role_queries<P: Group>(role_queries: &Dispatcher<P>) -> Self
    where
        RoleAccessQueries: SubsetOf<P>,
    {
        Self::new(role_queries.subset())
    }
}

impl<G: Group> PlatformRolesLive<G> {
    pub fn new(role_queries: Dispatcher<G>) -> Self {
        Self { role_queries }
    }
}

#[async_trait]
impl<G: Group> PlatformRoles for PlatformRolesLive<G>
where
    FindUserRolesQuery: InGroup<G>,
{
    #[tracing::instrument(name = "PlatformRoles.isSuperAdmin", skip_all)]
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        let view = self
            .role_queries
            .execute(FindUserRolesQuery { user_id })
            .await?;
        Ok(view.roles.iter().any(|role| role == SUPER_ADMIN))
    }
}
