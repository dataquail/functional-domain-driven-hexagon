#![forbid(unsafe_code)]
//! The organization module's peer surface: the two policy-queries a peer's authorization asks
//! (is this user a member, and with which roles), and the event a peer reacts to when an
//! organization is created. Every other message stays inside the module.

pub mod organization_access_queries {
    use organization_application::queries::OrganizationQueryGroup;
    pub use organization_application::queries::find_membership::policy_query::{
        FindMembershipQuery, MembershipView,
    };
    pub use organization_application::queries::find_user_organization_roles::policy_query::{
        FindUserOrganizationRolesQuery, UserOrganizationRolesView,
    };

    cqrs::subset! {
        pub struct OrganizationAccessQueries = OrganizationQueryGroup {
            FindMembershipQuery,
            FindUserOrganizationRolesQuery,
        }
    }
}

pub mod organization_access_domain_events {
    pub use organization_domain::organization::events::OrganizationCreated;
}
