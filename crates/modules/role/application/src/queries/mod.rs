pub mod find_user_roles;

// A policy-query (ADR-0022): other modules' ACL adapters reach it through this module's own
// dispatch surface, so no bus routes this group.
cqrs::query_group! {
    pub struct RoleQueryGroup;
    pub struct RoleQueryHandlers {
        find_user_roles: find_user_roles::policy_query::FindUserRolesQuery,
    }
}
