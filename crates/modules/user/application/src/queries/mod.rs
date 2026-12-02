pub mod find_user_id_by_email;
pub mod find_users;
pub mod find_users_by_ids;

// `FindUsersQuery` is dispatched by an endpoint through the app-wide bus; the other two are each
// reached by one peer's adapter, through this module's own surface.
cqrs::query_group! {
    pub struct UserQueryGroup;
    pub struct UserQueryHandlers {
        find_users: find_users::query::FindUsersQuery,
        find_users_by_ids: find_users_by_ids::query::FindUsersByIdsQuery,
        find_user_id_by_email: find_user_id_by_email::query::FindUserIdByEmailQuery,
    }
}
