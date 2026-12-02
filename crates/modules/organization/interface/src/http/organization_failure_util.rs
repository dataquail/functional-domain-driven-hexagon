use authz::{AuthzError, ScopedAuthzError};
use contracts::ids::OrganizationId as ContractOrganizationId;
use contracts::organization::OrganizationNotFoundError;
use kernel::ddd::OrganizationId;
use kernel::ports::AppAuthz;
use platform_infra::http::{HttpFailure, IntoHttpFailure};

/// The contract's 404 for an organization, as every endpoint of the group words it.
pub fn organization_not_found(organization_id: OrganizationId) -> HttpFailure {
    HttpFailure::declared(&OrganizationNotFoundError {
        organization_id: ContractOrganizationId::new(organization_id.into_uuid()),
        message: format!("Organization {organization_id} not found"),
    })
}

/// An organization the resolver could not find is the group's own 404, not the generic one;
/// every other authorization failure keeps its usual mapping.
pub fn organization_authz_failure(
    organization_id: OrganizationId,
) -> impl FnOnce(ScopedAuthzError<AppAuthz>) -> HttpFailure {
    move |error| match error {
        AuthzError::ResourceMissing(_) => organization_not_found(organization_id),
        other => other.into_http_failure(),
    }
}
