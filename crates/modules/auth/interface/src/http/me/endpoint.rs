use auth_application::queries::find_current_user::query::FindCurrentUserQuery;
use axum::extract::State;
use contracts::auth_session::CurrentUserResponse;
use contracts::ids::UserId;
use cqrs::QueryBus;
use platform_infra::auth::Caller;
use platform_infra::http::{ApiJson, HttpFailure, recover_persistence_unavailable};

pub async fn me_endpoint(
    Caller(caller): Caller,
    State(query_bus): State<QueryBus>,
) -> Result<ApiJson<CurrentUserResponse>, HttpFailure> {
    let view = query_bus
        .execute(FindCurrentUserQuery {
            user_id: caller.user_id,
        })
        .await
        .map_err(|failure| {
            HttpFailure::from_failure(failure, |down| {
                HttpFailure::declared(&recover_persistence_unavailable(down))
            })
        })?;
    Ok(ApiJson(CurrentUserResponse {
        user_id: UserId::new(view.user_id.into_uuid()),
        is_super_admin: view.is_super_admin,
    }))
}
