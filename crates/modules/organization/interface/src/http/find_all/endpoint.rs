use axum::extract::State;
use contracts::DateTimeUtc;
use contracts::ids::OrganizationId;
use contracts::organization::Organization;
use contracts::organization_admin::{
    FindAllOrganizationsParams, FindAllSuccess, PaginatedOrganizations,
};
use cqrs::QueryBus;
use kernel::ports::{Action, HasPermissions};
use organization_application::policies::policies::OrganizationCollectionResource;
use organization_application::queries::find_all_organizations::query::{
    FindAllOrganizationsQuery, OrganizationView,
};
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Query};

fn to_contract(view: OrganizationView) -> Organization {
    Organization {
        id: OrganizationId::new(view.id.into_uuid()),
        name: view.name,
        created_at: DateTimeUtc::new(view.created_at),
        updated_at: DateTimeUtc::new(view.updated_at),
        deleted_at: view.deleted_at.map(DateTimeUtc::new),
    }
}

/// The super-admin listing of every organization.
pub async fn find_all_endpoint(
    Caller(caller): Caller,
    Query(params): Query<FindAllOrganizationsParams>,
    State(permissions): State<HasPermissions>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<FindAllSuccess>, HttpFailure> {
    permissions
        .has_permissions::<OrganizationCollectionResource>(&caller, Action::Read)
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    let page = query_bus
        .execute(FindAllOrganizationsQuery {
            page: params.page,
            page_size: params.page_size,
            include_deleted: params.includes_deleted(),
        })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(PaginatedOrganizations {
        organizations: page.organizations.into_iter().map(to_contract).collect(),
        page: page.page,
        page_size: page.page_size,
        total: page.total,
    }))
}
