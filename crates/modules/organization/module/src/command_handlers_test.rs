use cqrs::testing::check_serializable;
use organization_application::commands::OrganizationCommandGroup;
use organization_application::commands::accept_invitation::command::AcceptInvitationCommand;
use organization_application::commands::create_organization::command::CreateOrganizationCommand;
use organization_application::commands::grant_organization_role::command::GrantOrganizationRoleCommand;
use organization_application::commands::invite_user::command::InviteUserCommand;
use organization_application::commands::leave_organization::command::LeaveOrganizationCommand;
use organization_application::commands::remove_member::command::RemoveMemberCommand;
use organization_application::commands::resend_invitation::command::ResendInvitationCommand;
use organization_application::commands::restore_organization::command::RestoreOrganizationCommand;
use organization_application::commands::revoke_invitation::command::RevokeInvitationCommand;
use organization_application::commands::revoke_organization_role::command::RevokeOrganizationRoleCommand;
use organization_application::commands::send_invitation_email::command::SendInvitationEmailCommand;
use organization_application::commands::soft_delete_organization::command::SoftDeleteOrganizationCommand;
use pretty_assertions::assert_eq;

#[test]
fn every_organization_command_can_travel_as_json() {
    let problems = check_serializable::<OrganizationCommandGroup>()
        .message::<CreateOrganizationCommand>()
        .message::<AcceptInvitationCommand>()
        .message::<InviteUserCommand>()
        .message::<ResendInvitationCommand>()
        .message::<RevokeInvitationCommand>()
        .message::<GrantOrganizationRoleCommand>()
        .message::<RevokeOrganizationRoleCommand>()
        .message::<LeaveOrganizationCommand>()
        .message::<RemoveMemberCommand>()
        .message::<RestoreOrganizationCommand>()
        .message::<SoftDeleteOrganizationCommand>()
        .message::<SendInvitationEmailCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
