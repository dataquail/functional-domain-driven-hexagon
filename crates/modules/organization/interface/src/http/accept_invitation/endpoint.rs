use axum::extract::State;
use contracts::ids::OrganizationId;
use contracts::invitations::{AcceptInvitationResponse, AcceptSuccess, TokenParams};
use contracts::organization::{
    InvitationGoneError, InvitationGoneReason, InvitationNotFoundError,
    SuperAdminCannotOwnOrganizationError,
};
use cqrs::CommandBus;
use organization_application::commands::accept_invitation::command::{
    AcceptInvitationCommand, AcceptInvitationError, AcceptedOrganizationId,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Path, recover_persistence_unavailable};

fn gone(reason: InvitationGoneReason, message: &str) -> HttpFailure {
    HttpFailure::declared(&InvitationGoneError {
        reason,
        message: message.to_owned(),
    })
}

fn to_http(error: AcceptInvitationError) -> HttpFailure {
    match error {
        AcceptInvitationError::InvitationTokenNotFound(_) => {
            HttpFailure::declared(&InvitationNotFoundError {
                message: "Invitation not found".to_owned(),
            })
        }
        AcceptInvitationError::InvitationAlreadyAccepted(_) => gone(
            InvitationGoneReason::Accepted,
            "This invitation has already been accepted.",
        ),
        AcceptInvitationError::InvitationRevoked(_) => gone(
            InvitationGoneReason::Revoked,
            "This invitation has been revoked.",
        ),
        AcceptInvitationError::InvitationExpired(_) => gone(
            InvitationGoneReason::Expired,
            "This invitation has expired.",
        ),
        AcceptInvitationError::SuperAdminCannotOwnOrganization(_) => {
            HttpFailure::declared(&SuperAdminCannotOwnOrganizationError {
                message: "Super-admins don't join organizations.".to_owned(),
            })
        }
        AcceptInvitationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// The token is the credential: whoever holds it joins, so there is no authorization check.
pub async fn accept_invitation_endpoint(
    Caller(caller): Caller,
    Path(params): Path<TokenParams>,
    State(command_bus): State<CommandBus>,
) -> Result<ApiJson<AcceptSuccess>, HttpFailure> {
    let AcceptedOrganizationId(organization_id) = command_bus
        .execute(AcceptInvitationCommand {
            token: params.token,
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(AcceptInvitationResponse {
        organization_id: OrganizationId::new(organization_id.into_uuid()),
    }))
}
