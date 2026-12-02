pub mod accept_invitation;
pub mod create_organization;
pub mod grant_organization_role;
pub mod invite_user;
pub mod leave_organization;
pub mod remove_member;
pub mod resend_invitation;
pub mod restore_organization;
pub mod revoke_invitation;
pub mod revoke_organization_role;
pub mod send_invitation_email;
pub mod soft_delete_organization;

cqrs::command_group! {
    pub struct OrganizationCommandGroup;
    pub struct OrganizationCommandHandlers {
        create_organization: create_organization::command::CreateOrganizationCommand,
        accept_invitation: accept_invitation::command::AcceptInvitationCommand,
        invite_user: invite_user::command::InviteUserCommand,
        resend_invitation: resend_invitation::command::ResendInvitationCommand,
        revoke_invitation: revoke_invitation::command::RevokeInvitationCommand,
        grant_organization_role: grant_organization_role::command::GrantOrganizationRoleCommand,
        revoke_organization_role: revoke_organization_role::command::RevokeOrganizationRoleCommand,
        leave_organization: leave_organization::command::LeaveOrganizationCommand,
        remove_member: remove_member::command::RemoveMemberCommand,
        restore_organization: restore_organization::command::RestoreOrganizationCommand,
        soft_delete_organization: soft_delete_organization::command::SoftDeleteOrganizationCommand,
        send_invitation_email: send_invitation_email::command::SendInvitationEmailCommand,
    }
}
