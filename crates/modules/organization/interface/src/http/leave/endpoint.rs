use axum::extract::State;
use contracts::organization::{MembershipNotFoundError, OrgParams};
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use organization_application::commands::leave_organization::command::{
    LeaveOrganizationCommand, LeaveOrganizationError,
};
use platform_infra::auth::Caller;
use platform_infra::http::{EmptyBody, HttpFailure, Path, recover_persistence_unavailable};

fn to_http(error: LeaveOrganizationError) -> HttpFailure {
    match error {
        LeaveOrganizationError::MembershipNotFound(_) => {
            HttpFailure::declared(&MembershipNotFoundError {
                message: "You aren't a member of this organization".to_owned(),
            })
        }
        LeaveOrganizationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// No authorization check: leaving only ever removes the caller's own membership.
pub async fn leave_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(command_bus): State<CommandBus>,
) -> Result<EmptyBody, HttpFailure> {
    command_bus
        .execute(LeaveOrganizationCommand {
            user_id: caller.user_id,
            organization_id: OrganizationId::new(params.org_id.into_uuid()),
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
