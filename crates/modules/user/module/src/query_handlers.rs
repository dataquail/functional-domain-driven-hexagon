use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;
use user_application::queries::find_user_id_by_email::handler::find_user_id_by_email_handler;
use user_application::queries::find_user_id_by_email::query::FindUserIdByEmailQuery;
use user_application::queries::find_users::handler::find_users_handler;
use user_application::queries::find_users::query::FindUsersQuery;
use user_application::queries::find_users_by_ids::handler::find_users_by_ids_handler;
use user_application::queries::find_users_by_ids::query::FindUsersByIdsQuery;
use user_application::queries::{UserQueryGroup, UserQueryHandlers};

/// A batch's size spots a runaway fan-out; the ids themselves, and an email, are not span-safe.
fn span_attributes() -> SpanAttributes<UserQueryGroup> {
    SpanAttributes::new()
        .with(|query: &FindUsersQuery| {
            vec![
                ("query.page", query.page.into()),
                ("query.pageSize", query.page_size.into()),
            ]
        })
        .with(|query: &FindUsersByIdsQuery| {
            let count = i64::try_from(query.ids.len()).unwrap_or(i64::MAX);
            vec![("query.id.count", count.into())]
        })
}

/// This module's slice of the read-side dispatch surface.
pub fn user_queries(database: &Database) -> Dispatcher<UserQueryGroup> {
    let (page, ids, email) = (database.clone(), database.clone(), database.clone());
    Dispatcher::new(
        handlers_of(UserQueryHandlers {
            find_users: handler(move |query: FindUsersQuery| {
                let database = page.clone();
                async move { find_users_handler(&database, query).await }
            }),
            find_users_by_ids: handler(move |query: FindUsersByIdsQuery| {
                let database = ids.clone();
                async move { find_users_by_ids_handler(&database, query).await }
            }),
            find_user_id_by_email: handler(move |query: FindUserIdByEmailQuery| {
                let database = email.clone();
                async move { find_user_id_by_email_handler(&database, query).await }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
