use authz::{BoxResolver, ResolveError, resolver_fn};
use cqrs::Dispatcher;
use kernel::ports::{AppAuthz, ResourceNotFound};

use crate::policies::is_org_super_admin_policy::into_check_failure;
use crate::policies::policies::OrganizationResource;
use crate::queries::OrganizationQueryGroup;
use crate::queries::find_organization_by_id::query::FindOrganizationByIdQuery;

/// Loads the `organization` resource off the read side, so an unknown id is told apart from a
/// refusal. Soft-deleted organizations resolve too: restoring one has to reach it.
pub fn organization_resolver(
    organization_queries: Dispatcher<OrganizationQueryGroup>,
) -> BoxResolver<AppAuthz, OrganizationResource> {
    resolver_fn(move |organization_id| {
        let found = organization_queries.execute(FindOrganizationByIdQuery {
            organization_id: *organization_id,
        });
        Box::pin(async move {
            found
                .await
                .map_err(|failure| ResolveError::Failure(into_check_failure(failure)))?
                .ok_or_else(|| ResolveError::Missing(ResourceNotFound::new("")))
        })
    })
}
