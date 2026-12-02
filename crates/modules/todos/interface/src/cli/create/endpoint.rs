use axum::extract::State;
use contracts::cli_todos::{CliCreateTodoPayload, CliTodo, CreateSuccess, OrgParams};
use contracts::ids::TodoId;
use cqrs::CommandBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path, Payload};
use todos_application::commands::create_todo::command::CreateTodoCommand;
use todos_application::policies::policies::TodoCollectionResource;

pub async fn create_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(command_bus): State<CommandBus>,
    Payload(payload): Payload<CliCreateTodoPayload>,
) -> Result<ApiJson<CreateSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<TodoCollectionResource>(&caller, Action::Create, &organization_id)
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    let todo = command_bus
        .execute(CreateTodoCommand {
            title: payload.title,
            organization_id,
            user_id: caller.user_id,
        })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(CliTodo {
        id: TodoId::new(todo.id.into_uuid()),
        title: todo.title,
        completed: todo.completed,
    }))
}
