use cqrs::testing::check_serializable;
use organization_application::queries::OrganizationQueryGroup;
use organization_application::queries::find_all_organizations::query::FindAllOrganizationsQuery;
use organization_application::queries::find_membership::policy_query::FindMembershipQuery;
use organization_application::queries::find_my_organizations::query::FindMyOrganizationsQuery;
use organization_application::queries::find_organization_by_id::query::FindOrganizationByIdQuery;
use organization_application::queries::find_organization_memberships::query::FindOrganizationMembershipsQuery;
use organization_application::queries::find_pending_invitations::query::FindPendingInvitationsQuery;
use organization_application::queries::find_user_organization_roles::policy_query::FindUserOrganizationRolesQuery;
use pretty_assertions::assert_eq;

#[test]
fn every_organization_query_can_travel_as_json() {
    let problems = check_serializable::<OrganizationQueryGroup>()
        .message::<FindMembershipQuery>()
        .message::<FindOrganizationMembershipsQuery>()
        .message::<FindAllOrganizationsQuery>()
        .message::<FindMyOrganizationsQuery>()
        .message::<FindOrganizationByIdQuery>()
        .message::<FindPendingInvitationsQuery>()
        .message::<FindUserOrganizationRolesQuery>()
        .finish();

    assert_eq!(problems, vec![]);
}
