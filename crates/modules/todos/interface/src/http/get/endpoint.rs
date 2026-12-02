use axum::extract::State;
use contracts::ids::TodoId;
use contracts::todos::{GetSuccess, OrgParams, Todo};
use cqrs::QueryBus;
use kernel::ddd::OrganizationId;
use kernel::ports::{Action, HasPermissions};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Path};
use todos_application::policies::policies::TodoCollectionResource;
use todos_application::queries::list_todos::query::{ListTodosQuery, ListTodosTodoView};

fn to_contract(view: ListTodosTodoView) -> Todo {
    Todo {
        id: TodoId::new(view.id.into_uuid()),
        title: view.title,
        completed: view.completed,
    }
}

pub async fn get_endpoint(
    Caller(caller): Caller,
    Path(params): Path<OrgParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<GetSuccess>, HttpFailure> {
    let organization_id = OrganizationId::new(params.org_id.into_uuid());
    permissions
        .has_scoped_permissions::<TodoCollectionResource>(&caller, Action::Read, &organization_id)
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    let result = query_bus
        .execute(ListTodosQuery { organization_id })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(result.todos.into_iter().map(to_contract).collect()))
}
