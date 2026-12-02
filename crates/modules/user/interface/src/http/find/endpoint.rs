use axum::extract::State;
use contracts::DateTimeUtc;
use contracts::ids::UserId;
use contracts::user::{Address, FindUsersParams, PaginatedUsers, User};
use cqrs::QueryBus;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, IntoHttpFailure, Query};
use user_application::queries::find_users::query::{FindUsersQuery, UserView, UsersPage};

fn to_contract(view: UserView) -> User {
    User {
        id: UserId::new(view.id.into_uuid()),
        email: view.email,
        address: view.address.map(|address| Address {
            country: address.country,
            street: address.street,
            postal_code: address.postal_code,
        }),
        created_at: DateTimeUtc::new(view.created_at),
        updated_at: DateTimeUtc::new(view.updated_at),
    }
}

fn to_paginated_users(page: UsersPage) -> PaginatedUsers {
    PaginatedUsers {
        users: page.users.into_iter().map(to_contract).collect(),
        page: page.page,
        page_size: page.page_size,
        total: page.total,
    }
}

pub async fn find_endpoint(
    Caller(_): Caller,
    Query(params): Query<FindUsersParams>,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<PaginatedUsers>, HttpFailure> {
    let page = query_bus
        .execute(FindUsersQuery {
            page: params.page,
            page_size: params.page_size,
        })
        .await
        .map_err(IntoHttpFailure::into_http_failure)?;
    Ok(ApiJson(to_paginated_users(page)))
}
