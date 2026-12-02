use axum::extract::State;
use contracts::organization::{
    InvitationGoneError, InvitationGoneReason, InvitationNotFoundError, OrgInvitationParams,
};
use cqrs::CommandBus;
use kernel::ddd::{InvitationId, OrganizationId};
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::resend_invitation::command::{
    ResendInvitationCommand, ResendInvitationError,
};
use organization_application::policies::policies::OrganizationResource;
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::organization_authz_failure;

/// A resent link is good for another week.
const INVITATION_TTL_SECONDS: i64 = 60 * 60 * 24 * 7;

fn gone(reason: InvitationGoneReason, message: &str) -> HttpFailure {
    HttpFailure::declared(&InvitationGoneError {
        reason,
        message: message.to_owned(),
    })
}

fn to_http(error: ResendInvitationError) -> HttpFailure {
    match error {
        ResendInvitationError::InvitationNotFound(_) => {
            HttpFailure::declared(&InvitationNotFoundError {
                message: "Invitation not found".to_owned(),
            })
        }
        ResendInvitationError::InvitationAlreadyAccepted(_) => gone(
            InvitationGoneReason::Accepted,
            "Invitation already accepted; nothing to resend.",
        ),
        ResendInvitationError::InvitationAlreadyRevoked(_) => gone(
            InvitationGoneReason::Revoked,
            "Invitation was revoked; issue a new invite instead.",
        ),
        ResendInvitationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn resend_invitation_endpoint(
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
        .execute(ResendInvitationCommand {
            invitation_id: InvitationId::new(params.invitation_id.into_uuid()),
            ttl_seconds: INVITATION_TTL_SECONDS,
            actor_user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
