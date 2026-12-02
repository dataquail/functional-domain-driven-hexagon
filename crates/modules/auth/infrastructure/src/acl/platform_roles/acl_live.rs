use std::sync::Arc;

use async_trait::async_trait;
use auth_domain::ports::acl::platform_roles_acl::PlatformRoles;
use auth_imports::role_access_queries::{FindUserRolesQuery, RoleAccessQueries};
use cqrs::{BoxFuture, Dispatcher, HandlerResult};
use kernel::ddd::{Failure, PersistenceUnavailable, UserId};

const SUPER_ADMIN: &str = "super_admin";

type FindUserRoles = Arc<
    dyn Fn(FindUserRolesQuery) -> BoxFuture<'static, HandlerResult<FindUserRolesQuery>>
        + Send
        + Sync,
>;

/// Dispatches the role module's published policy query and narrows its role names to the port's
/// one boolean.
pub struct PlatformRolesLive {
    find_user_roles: FindUserRoles,
}

impl PlatformRolesLive {
    pub fn new(role_queries: Dispatcher<RoleAccessQueries>) -> Self {
        Self::over(Arc::new(move |query| Box::pin(role_queries.execute(query))))
    }

    /// Over any answer to the policy query, so a test can stand in for the role module.
    pub fn over(find_user_roles: FindUserRoles) -> Self {
        Self { find_user_roles }
    }
}

#[async_trait]
impl PlatformRoles for PlatformRolesLive {
    #[tracing::instrument(name = "PlatformRoles.isSuperAdmin", skip_all)]
    async fn is_super_admin(
        &self,
        user_id: UserId,
    ) -> Result<bool, Failure<PersistenceUnavailable>> {
        let view = (self.find_user_roles)(FindUserRolesQuery { user_id }).await?;
        Ok(view.roles.iter().any(|role| role == SUPER_ADMIN))
    }
}
