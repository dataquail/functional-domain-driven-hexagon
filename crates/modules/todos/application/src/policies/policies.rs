use std::sync::Arc;

use authz::{BoxCheck, PolicyContribution, Resource, ScopedResource, any_of};
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, AppAuthz};
use todos_domain::ports::acl::organization_access_acl::OrganizationAccess;
use todos_domain::ports::acl::platform_roles_acl::PlatformRoles;

use crate::policies::is_todo_org_member_policy::is_todo_org_member_check;
use crate::policies::is_todo_super_admin_policy::is_todo_super_admin_check;
use crate::policies::resource_resolvers::{TodoOrgContext, TodoResourceId};

/// One organization's todos: `create` a todo in it and `read` its list.
pub struct TodoCollectionResource;

impl Resource for TodoCollectionResource {
    const NAME: &'static str = "todoCollection";
}

impl ScopedResource for TodoCollectionResource {
    type Id = OrganizationId;
    type Loaded = TodoOrgContext;
}

/// One todo, through its organization's path: `update` and `delete` it.
pub struct TodoResource;

impl Resource for TodoResource {
    const NAME: &'static str = "todo";
}

impl ScopedResource for TodoResource {
    type Id = TodoResourceId;
    type Loaded = TodoOrgContext;
}

/// Every todo action: a super-admin, or a member of the todo's organization. Both ports come from
/// other modules, through this module's ACL adapters.
pub fn todo_policies(
    platform_roles: Arc<dyn PlatformRoles>,
    organization_access: Arc<dyn OrganizationAccess>,
) -> PolicyContribution<AppAuthz> {
    let member_check = || -> BoxCheck<AppAuthz, TodoOrgContext> {
        any_of(vec![
            is_todo_super_admin_check(Arc::clone(&platform_roles)),
            is_todo_org_member_check(Arc::clone(&organization_access)),
        ])
    };
    PolicyContribution::new()
        .scoped::<TodoCollectionResource>(Action::Create, member_check())
        .scoped::<TodoCollectionResource>(Action::Read, member_check())
        .scoped::<TodoResource>(Action::Update, member_check())
        .scoped::<TodoResource>(Action::Delete, member_check())
}
