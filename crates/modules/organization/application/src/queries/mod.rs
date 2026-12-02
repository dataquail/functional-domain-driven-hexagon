pub mod find_all_organizations;
pub mod find_membership;
pub mod find_my_organizations;
pub mod find_organization_by_id;
pub mod find_organization_memberships;
pub mod find_pending_invitations;
pub mod find_user_organization_roles;

// The two policy queries are dispatched by this module's own policies and published to peers'
// policies through the module's exports; the rest are dispatched by its endpoints.
cqrs::query_group! {
    pub struct OrganizationQueryGroup;
    pub struct OrganizationQueryHandlers {
        find_membership: find_membership::policy_query::FindMembershipQuery,
        find_organization_memberships: find_organization_memberships::query::FindOrganizationMembershipsQuery,
        find_all_organizations: find_all_organizations::query::FindAllOrganizationsQuery,
        find_my_organizations: find_my_organizations::query::FindMyOrganizationsQuery,
        find_organization_by_id: find_organization_by_id::query::FindOrganizationByIdQuery,
        find_pending_invitations: find_pending_invitations::query::FindPendingInvitationsQuery,
        find_user_organization_roles: find_user_organization_roles::policy_query::FindUserOrganizationRolesQuery,
    }
}
