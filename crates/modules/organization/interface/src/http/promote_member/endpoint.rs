use axum::extract::State;
use contracts::http_errors::Forbidden;
use contracts::organization::{
    OrgMemberParams, OrganizationRoleConflictError, OrganizationRoleConflictReason,
};
use cqrs::CommandBus;
use kernel::ddd::{OrganizationId, UserId};
use kernel::ports::{Action, HasPermissions};
use organization_application::commands::grant_organization_role::command::{
    GrantOrganizationRoleCommand, GrantOrganizationRoleError, OrganizationRoleValueObject,
};
use organization_application::policies::policies::OrganizationResource;

use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

use crate::http::organization_failure_util::organization_authz_failure;

fn to_http(error: GrantOrganizationRoleError) -> HttpFailure {
    match error {
        GrantOrganizationRoleError::AlreadyHasOrganizationRole(_) => {
            HttpFailure::declared(&OrganizationRoleConflictError {
                reason: OrganizationRoleConflictReason::AlreadyAdmin,
                message: "Member is already an admin of this organization".to_owned(),
            })
        }
        GrantOrganizationRoleError::CannotPromoteSelfInOrganization(_) => {
            HttpFailure::declared(&Forbidden::with_message("You cannot change your own role"))
        }
        GrantOrganizationRoleError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

pub async fn promote_member_endpoint(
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
        .execute(GrantOrganizationRoleCommand {
            user_id: UserId::new(params.user_id.into_uuid()),
            organization_id,
            role: OrganizationRoleValueObject::Admin,
            actor_user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
