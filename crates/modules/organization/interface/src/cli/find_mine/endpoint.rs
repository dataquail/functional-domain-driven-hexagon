use axum::extract::State;
use contracts::cli_organization::{CliOrganization, ListMineSuccess};
use contracts::ids::OrganizationId;
use cqrs::QueryBus;
use organization_application::queries::find_my_organizations::query::{
    FindMyOrganizationsQuery, MyOrganizationView,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure};

fn to_contract(view: MyOrganizationView) -> CliOrganization {
    CliOrganization {
        id: OrganizationId::new(view.id.into_uuid()),
        name: view.name,
        is_admin: view.is_admin,
    }
}

/// The CLI's view of the caller's organizations: just enough to pick one.
pub async fn find_mine_endpoint(
    Caller(caller): Caller,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<ListMineSuccess>, HttpFailure> {
    let view = query_bus
        .execute(FindMyOrganizationsQuery {
            user_id: caller.user_id,
        })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(
        view.organizations.into_iter().map(to_contract).collect(),
    ))
}
