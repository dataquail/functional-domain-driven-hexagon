use axum::extract::State;
use contracts::organization::{
    InvitationGoneError, InvitationGoneReason, InvitationNotFoundError, OrgInvitationParams,
};
use cqrs::CommandBus;
use kernel::ddd::{InvitationId, OrganizationId};
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::revoke_invitation::command::{
    RevokeInvitationCommand, RevokeInvitationError,
};
use organization_application::policies::policies::OrganizationResource;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::organization_authz_failure;

fn gone(reason: InvitationGoneReason, message: &str) -> HttpFailure {
    HttpFailure::declared(&InvitationGoneError {
        reason,
        message: message.to_owned(),
    })
}

fn to_http(error: RevokeInvitationError) -> HttpFailure {
    match error {
        RevokeInvitationError::InvitationNotFound(_) => {
            HttpFailure::declared(&InvitationNotFoundError {
                message: "Invitation not found".to_owned(),
            })
        }
        RevokeInvitationError::InvitationAlreadyAccepted(_) => gone(
            InvitationGoneReason::Accepted,
            "Invitation already accepted; use removeMember to undo.",
        ),
        RevokeInvitationError::InvitationAlreadyRevoked(_) => {
            gone(InvitationGoneReason::Revoked, "Invitation already revoked.")
        }
        RevokeInvitationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn revoke_invitation_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgInvitationParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    command_bus
        .execute(RevokeInvitationCommand {
            invitation_id: InvitationId::new(params.invitation_id.into_uuid()),

            actor_user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
