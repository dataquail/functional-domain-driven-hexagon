use axum::extract::State;
use contracts::ids::InvitationId;
use contracts::organization::{InviteUserPayload, InviteUserResponse, OrgParams};
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::invite_user::command::{
    InviteUserCommand, InvitedInvitationId,
};
use organization_application::policies::policies::OrganizationResource;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path, Payload};

use crate::http::organization_failure_util::organization_authz_failure;

/// An invitation link stays valid for a week.
const INVITATION_TTL_SECONDS: i64 = 60 * 60 * 24 * 7;

pub async fn invite_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<InviteUserPayload>,
) -> Result<ApiJson<InviteUserResponse>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    let InvitedInvitationId(invitation_id) = command_bus
        .execute(InviteUserCommand {
            organization_id,
            invitee_email: payload.email,
            ttl_seconds: INVITATION_TTL_SECONDS,
            actor_user_id: caller.user_id,
        })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(InviteUserResponse {
        invitation_id: InvitationId::new(invitation_id.into_uuid()),
    }))
}
