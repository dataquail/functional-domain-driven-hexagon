use axum::extract::State;
use contracts::DateTimeUtc;
use contracts::ids::OrganizationId;
use contracts::organization::{FindMineSuccess, MyOrganization};
use cqrs::QueryBus;
use organization_application::queries::find_my_organizations::query::{
    FindMyOrganizationsQuery, MyOrganizationView,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure};

fn to_contract(view: MyOrganizationView) -> MyOrganization {
    MyOrganization {
        id: OrganizationId::new(view.id.into_uuid()),
        name: view.name,
        created_at: DateTimeUtc::new(view.created_at),
        updated_at: DateTimeUtc::new(view.updated_at),
        deleted_at: view.deleted_at.map(DateTimeUtc::new),
        is_admin: view.is_admin,
    }
}

/// Any authenticated caller lists their own organizations.
pub async fn find_mine_endpoint(
    Caller(caller): Caller,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<FindMineSuccess>, HttpFailure> {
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
