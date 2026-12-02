use axum::extract::State;
use contracts::DateTimeUtc;
use contracts::ids::UserId;
use contracts::organization::{
    FindMembersSuccess, OrgParams, OrganizationMember, OrganizationMembersResponse,
};
use cqrs::QueryBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use organization_application::policies::policies::OrganizationResource;
use organization_application::queries::find_organization_memberships::query::{
    FindOrganizationMembershipsQuery, OrganizationMemberView,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path};

use crate::http::organization_failure_util::organization_authz_failure;

fn to_contract(view: OrganizationMemberView) -> OrganizationMember {
    OrganizationMember {
        user_id: UserId::new(view.user_id.into_uuid()),
        email: view.email,
        joined_at: DateTimeUtc::new(view.joined_at),
        is_admin: view.is_admin,
    }
}

/// Any member reads the roster.
pub async fn find_members_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<FindMembersSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<OrganizationResource>(&caller, Action::Read, &organization_id)
        .await
        .map_err(organization_authz_failure(organization_id))?;
    let members = query_bus
        .execute(FindOrganizationMembershipsQuery { organization_id })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(OrganizationMembersResponse {
        members: members.into_iter().map(to_contract).collect(),
    }))
}
