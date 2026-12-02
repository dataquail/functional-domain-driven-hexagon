use std::sync::Arc;

use authz::{BoxCheck, check_fn};
use kernel::ports::{AppAuthz, CurrentUser};
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;

use crate::policies::resource_resolvers::TodoOrgContext;

/// Is the caller a member of the todo's organization? Shared by both todo resources.
pub fn is_todo_org_member_check(
    organization_access: Arc<dyn OrganizationAccess>,
) -> BoxCheck<AppAuthz, TodoOrgContext> {
    check_fn(move |caller: &CurrentUser, resource: &TodoOrgContext| {
        let organization_access = Arc::clone(&organization_access);
        let (user_id, organization_id) = (caller.user_id, resource.organization_id);
        Box::pin(async move {
            organization_access
                .is_member(user_id, organization_id)
                .await
        })
    })
}
