use authz::{BoxResolver, resolver_fn};
use kernel::ddd::OrganizationId;
use kernel::ports::AppAuthz;

use crate::policies::policies::BillingResource;

/// The resource's identity is the organization's: nothing is loaded before the check, so a
/// non-member does not learn whether a subscription exists.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BillingResourceContext {
    pub organization_id: OrganizationId,
}

pub fn billing_resolver() -> BoxResolver<AppAuthz, BillingResource> {
    resolver_fn(|organization_id: &OrganizationId| {
        let organization_id = *organization_id;
        Box::pin(async move { Ok(BillingResourceContext { organization_id }) })
    })
}
