#![forbid(unsafe_code)]
//! The role module's peer surface: the one question other modules' authorization may ask.

pub mod role_access_queries {
    use role_application::queries::RoleQueryGroup;
    pub use role_application::queries::find_user_roles::policy_query::{
        FindUserRolesQuery, UserRolesView,
    };

    cqrs::subset! {
        pub struct RoleAccessQueries = RoleQueryGroup { FindUserRolesQuery }
    }
}
