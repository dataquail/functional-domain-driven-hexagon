use axum::extract::State;
use contracts::ids::OrganizationId as ContractOrganizationId;
use contracts::organization::{OrganizationIdParams, OrganizationNotDeletedError};
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::restore_organization::command::{
    RestoreOrganizationCommand, RestoreOrganizationError,
};
use organization_application::policies::policies::OrganizationResource;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::{organization_authz_failure, organization_not_found};

fn to_http(error: RestoreOrganizationError) -> HttpFailure {
    match error {
        RestoreOrganizationError::OrganizationNotFound(missing) => {
            organization_not_found(missing.organization_id)
        }
        RestoreOrganizationError::OrganizationNotDeleted(active) => {
            HttpFailure::declared(&OrganizationNotDeletedError {
                organization_id: ContractOrganizationId::new(active.organization_id.into_uuid()),
                message: format!(
                    "Organization {} is not deleted; nothing to restore",
                    active.organization_id
                ),
            })
        }
        RestoreOrganizationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Restoring is an `update`: an organization's admins may undo a tombstone, not only super-admins.
pub async fn restore_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrganizationIdParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    let organization_id = OrganizationId::new(params.id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    command_bus
        .execute(RestoreOrganizationCommand { organization_id })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
