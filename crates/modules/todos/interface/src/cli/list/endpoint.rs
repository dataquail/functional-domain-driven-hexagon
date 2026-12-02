use axum::extract::State;
use contracts::cli_todos::{CliTodo, ListSuccess, OrgParams};
use contracts::ids::TodoId;
use cqrs::QueryBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path};
use todos_application::policies::policies::TodoCollectionResource;
use todos_application::queries::list_todos::query::{ListTodosQuery, ListTodosTodoView};

fn to_cli(view: ListTodosTodoView) -> CliTodo {
    CliTodo {
        id: TodoId::new(view.id.into_uuid()),
        title: view.title,
        completed: view.completed,
    }
}

pub async fn list_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<ListSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<TodoCollectionResource>(&caller, Action::Read, &organization_id)
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    let result = query_bus
        .execute(ListTodosQuery { organization_id })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(result.todos.into_iter().map(to_cli).collect()))
}
