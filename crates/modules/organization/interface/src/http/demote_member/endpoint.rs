use axum::extract::State;
use contracts::organization::{
    OrgMemberParams, OrganizationRoleConflictError, OrganizationRoleConflictReason,
};
use cqrs::CommandBus;
use kernel::ddd::{OrganizationId, UserId};
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::revoke_organization_role::command::{
    OrganizationRoleValueObject, RevokeOrganizationRoleCommand, RevokeOrganizationRoleError,
};
use organization_application::policies::policies::OrganizationResource;

use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::organization_authz_failure;

fn to_http(error: RevokeOrganizationRoleError) -> HttpFailure {
    match error {
        RevokeOrganizationRoleError::DoesNotHaveOrganizationRole(_) => {
            HttpFailure::declared(&OrganizationRoleConflictError {
                reason: OrganizationRoleConflictReason::NotAdmin,
                message: "Member is not an admin of this organization".to_owned(),
            })
        }
        RevokeOrganizationRoleError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn demote_member_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgMemberParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    command_bus
        .execute(RevokeOrganizationRoleCommand {
            user_id: UserId::new(params.user_id.into_uuid()),
            organization_id,
            role: OrganizationRoleValueObject::Admin,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
