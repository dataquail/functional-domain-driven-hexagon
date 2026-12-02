use axum::extract::State;
use contracts::organization::OrganizationIdParams;
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::soft_delete_organization::command::{
    SoftDeleteOrganizationCommand, SoftDeleteOrganizationError,
};
use organization_application::policies::policies::OrganizationResource;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::{organization_authz_failure, organization_not_found};

/// An already-deleted organization is filtered out by the command's load, so a second delete
/// answers the same 404 as an unknown id.
fn to_http(error: SoftDeleteOrganizationError) -> HttpFailure {
    match error {
        SoftDeleteOrganizationError::OrganizationNotFound(missing) => {
            organization_not_found(missing.organization_id)
        }
        SoftDeleteOrganizationError::OrganizationAlreadyDeleted(deleted) => {
            organization_not_found(deleted.organization_id)
        }
        SoftDeleteOrganizationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn soft_delete_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrganizationIdParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    let organization_id = OrganizationId::new(params.id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Delete, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    command_bus
        .execute(SoftDeleteOrganizationCommand { organization_id })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
