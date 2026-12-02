use auth_domain::ports::acl::platform_roles_acl::PlatformRoles;
use cqrs::HandlerResult;

use super::query::{CurrentUserView, FindCurrentUserQuery};

/// No SQL of its own: the caller arrives on the query, and the role is the role module's.
#[tracing::instrument(name = "findCurrentUserHandler", skip_all)]
pub async fn find_current_user_handler(
    roles: &dyn PlatformRoles,
    query: FindCurrentUserQuery,
) -> HandlerResult<FindCurrentUserQuery> {
    let is_super_admin = roles.is_super_admin(query.user_id).await?;
    Ok(CurrentUserView {
        user_id: query.user_id,
        is_super_admin,
    })
}
