pub mod find_api_token_by_hash;
pub mod find_current_user;
pub mod find_session;
pub mod list_my_api_tokens;

cqrs::query_group! {
    pub struct AuthQueryGroup;
    pub struct AuthQueryHandlers {
        find_current_user: find_current_user::query::FindCurrentUserQuery,
        find_session: find_session::query::FindSessionQuery,
        find_api_token_by_hash: find_api_token_by_hash::query::FindApiTokenByHashQuery,
        list_my_api_tokens: list_my_api_tokens::query::ListMyApiTokensQuery,
    }
}
