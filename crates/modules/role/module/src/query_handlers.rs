use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;
use role_application::queries::find_user_roles::handler::find_user_roles_handler;
use role_application::queries::find_user_roles::policy_query::FindUserRolesQuery;
use role_application::queries::{RoleQueryGroup, RoleQueryHandlers};

fn span_attributes() -> SpanAttributes<RoleQueryGroup> {
    SpanAttributes::new()
        .with(|query: &FindUserRolesQuery| vec![("query.userId", query.user_id.to_string().into())])
}

/// The read surface four other modules' `PlatformRoles` adapters resolve directly; no bus routes
/// it, which keeps the modules whose handlers depend on it out of a cycle with the bus.
pub fn role_queries(database: &Database) -> Dispatcher<RoleQueryGroup> {
    let database = database.clone();
    Dispatcher::new(
        handlers_of(RoleQueryHandlers {
            find_user_roles: handler(move |query: FindUserRolesQuery| {
                let database = database.clone();
                async move { find_user_roles_handler(&database, query).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
