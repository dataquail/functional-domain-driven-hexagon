use axum::extract::State;
use contracts::ids::OrganizationId;
use contracts::organization::{
    CreateOrganizationPayload, CreateOrganizationResponse, SuperAdminCannotOwnOrganizationError,
};
use cqrs::CommandBus;
use organization_application::commands::create_organization::command::{
    CreateOrganizationCommand, CreateOrganizationError, CreatedOrganizationId,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, Payload, recover_persistence_unavailable};

fn to_http(error: CreateOrganizationError) -> HttpFailure {
    match error {
        CreateOrganizationError::SuperAdminCannotOwnOrganization(_) => {
            HttpFailure::declared(&SuperAdminCannotOwnOrganizationError {
                message: "Super-admins don't own organizations.".to_owned(),
            })
        }
        CreateOrganizationError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

/// Any authenticated caller but a super-admin creates an organization they then administer.
pub async fn create_endpoint(
    Caller(caller): Caller,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<CreateOrganizationPayload>,
) -> Result<ApiJson<CreateOrganizationResponse>, HttpFailure> {
    let CreatedOrganizationId(id) = command_bus
        .execute(CreateOrganizationCommand {
            name: payload.name,
            actor_user_id: caller.user_id,
        })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(ApiJson(CreateOrganizationResponse {
        id: OrganizationId::new(id.into_uuid()),
    }))
}
