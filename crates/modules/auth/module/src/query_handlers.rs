use std::sync::Arc;

use auth_application::queries::find_api_token_by_hash::handler::find_api_token_by_hash_handler;
use auth_application::queries::find_api_token_by_hash::query::FindApiTokenByHashQuery;
use auth_application::queries::find_current_user::handler::find_current_user_handler;
use auth_application::queries::find_current_user::query::FindCurrentUserQuery;
use auth_application::queries::find_session::handler::find_session_handler;
use auth_application::queries::find_session::query::FindSessionQuery;
use auth_application::queries::list_my_api_tokens::handler::list_my_api_tokens_handler;
use auth_application::queries::list_my_api_tokens::query::ListMyApiTokensQuery;
use auth_application::queries::{AuthQueryGroup, AuthQueryHandlers};
use auth_domain::ports::acl::platform_roles_acl::PlatformRoles;
use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;
use kernel::ports::Clock;

/// A token hash is secret-derived and never reaches a span; a session id is an opaque UUID.
fn span_attributes() -> SpanAttributes<AuthQueryGroup> {
    SpanAttributes::new()
        .with(|query: &FindCurrentUserQuery| vec![("user.id", query.user_id.to_string().into())])
        .with(|query: &FindSessionQuery| {
            vec![("auth.session.id", query.session_id.to_string().into())]
        })
        .with(|query: &ListMyApiTokensQuery| vec![("user.id", query.user_id.to_string().into())])
}

/// This module's slice of the read-side dispatch surface.
pub fn auth_queries(
    database: &Database,
    clock: Arc<dyn Clock>,
    roles: Arc<dyn PlatformRoles>,
) -> Dispatcher<AuthQueryGroup> {
    let (session_db, token_db, list_db) = (database.clone(), database.clone(), database.clone());
    let (session_clock, token_clock) = (Arc::clone(&clock), clock);
    Dispatcher::new(
        handlers_of(AuthQueryHandlers {
            find_current_user: handler(move |query: FindCurrentUserQuery| {
                let roles = Arc::clone(&roles);
                async move { find_current_user_handler(&*roles, query).await }
            }),
            find_session: handler(move |query: FindSessionQuery| {
                let (database, clock) = (session_db.clone(), Arc::clone(&session_clock));
                async move { find_session_handler(&database, &*clock, query).await }
            }),
            find_api_token_by_hash: handler(move |query: FindApiTokenByHashQuery| {
                let (database, clock) = (token_db.clone(), Arc::clone(&token_clock));
                async move { find_api_token_by_hash_handler(&database, &*clock, query).await }
            }),
            list_my_api_tokens: handler(move |query: ListMyApiTokensQuery| {
                let database = list_db.clone();
                async move { list_my_api_tokens_handler(&database, query).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
