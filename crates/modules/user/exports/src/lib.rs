#![forbid(unsafe_code)]
//! The user module's peer surface, one subset per consumer: auth provisions or finds a user, and
//! organization reads members' emails. `DeleteUserCommand` and `FindUsersQuery` are in no subset.

pub mod user_access_commands {
    use user_application::commands::UserCommandGroup;
    pub use user_application::commands::create_user::command::{
        CreateUserCommand, CreateUserError, CreatedUserId,
    };

    cqrs::subset! {
        pub struct UserAccessCommands = UserCommandGroup { CreateUserCommand }
    }
}

pub mod user_access_queries {
    use user_application::queries::UserQueryGroup;
    pub use user_application::queries::find_users::query::{AddressView, UserView};
    pub use user_application::queries::find_users_by_ids::query::FindUsersByIdsQuery;

    cqrs::subset! {
        pub struct UserAccessQueries = UserQueryGroup { FindUsersByIdsQuery }
    }
}

pub mod user_sign_in_access_queries {
    use user_application::queries::UserQueryGroup;
    pub use user_application::queries::find_user_id_by_email::query::{
        FindUserIdByEmailQuery, UserIdByEmail,
    };

    cqrs::subset! {
        pub struct UserSignInAccessQueries = UserQueryGroup { FindUserIdByEmailQuery }
    }
}

/// Part of `CreateUserCommand`'s published failure channel: a provisioning peer names it to
/// translate the outcome.
pub mod user_access_errors {
    pub use user_domain::user::errors::UserAlreadyExists;
}
