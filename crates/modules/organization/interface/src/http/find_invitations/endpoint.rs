use axum::extract::State;
use contracts::DateTimeUtc;
use contracts::ids::InvitationId;
use contracts::organization::{
    FindInvitationsSuccess, OrgParams, PendingInvitation, PendingInvitationStatus,
    PendingInvitationsResponse,
};
use cqrs::QueryBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use organization_application::policies::policies::OrganizationResource;
use organization_application::queries::find_pending_invitations::query::{
    FindPendingInvitationsQuery, PendingInvitationStatus as ViewStatus, PendingInvitationView,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path};

use crate::http::organization_failure_util::organization_authz_failure;

fn to_contract(view: PendingInvitationView) -> PendingInvitation {
    PendingInvitation {
        invitation_id: InvitationId::new(view.invitation_id.into_uuid()),
        invitee_email: view.invitee_email,
        status: match view.status {
            ViewStatus::Pending => PendingInvitationStatus::Pending,
            ViewStatus::Expired => PendingInvitationStatus::Expired,
        },
        expires_at: DateTimeUtc::new(view.expires_at),
        created_at: DateTimeUtc::new(view.created_at),
    }
}

/// The open invitations are an admin's concern, so listing them is an `update`, not a `read`.
pub async fn find_invitations_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<FindInvitationsSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Update, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    let invitations = query_bus
        .execute(FindPendingInvitationsQuery { organization_id })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(PendingInvitationsResponse {
        invitations: invitations.into_iter().map(to_contract).collect(),
    }))
}
