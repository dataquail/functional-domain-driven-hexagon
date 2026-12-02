use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, EventBus, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use organization_application::commands::accept_invitation::command::AcceptInvitationCommand;
use organization_application::commands::accept_invitation::handler::accept_invitation_handler;
use organization_application::commands::create_organization::command::CreateOrganizationCommand;
use organization_application::commands::create_organization::handler::{
    CreateOrganizationDependencies, create_organization_handler,
};
use organization_application::commands::grant_organization_role::command::GrantOrganizationRoleCommand;
use organization_application::commands::grant_organization_role::handler::grant_organization_role_handler;
use organization_application::commands::invite_user::command::InviteUserCommand;
use organization_application::commands::invite_user::handler::invite_user_handler;
use organization_application::commands::leave_organization::command::LeaveOrganizationCommand;
use organization_application::commands::leave_organization::handler::leave_organization_handler;
use organization_application::commands::remove_member::command::RemoveMemberCommand;
use organization_application::commands::remove_member::handler::remove_member_handler;
use organization_application::commands::resend_invitation::command::ResendInvitationCommand;
use organization_application::commands::resend_invitation::handler::resend_invitation_handler;
use organization_application::commands::restore_organization::command::RestoreOrganizationCommand;
use organization_application::commands::restore_organization::handler::restore_organization_handler;
use organization_application::commands::revoke_invitation::command::RevokeInvitationCommand;
use organization_application::commands::revoke_invitation::handler::revoke_invitation_handler;
use organization_application::commands::revoke_organization_role::command::RevokeOrganizationRoleCommand;
use organization_application::commands::revoke_organization_role::handler::revoke_organization_role_handler;
use organization_application::commands::send_invitation_email::command::SendInvitationEmailCommand;
use organization_application::commands::send_invitation_email::handler::send_invitation_email_handler;
use organization_application::commands::soft_delete_organization::command::SoftDeleteOrganizationCommand;
use organization_application::commands::soft_delete_organization::handler::soft_delete_organization_handler;
use organization_application::commands::{OrganizationCommandGroup, OrganizationCommandHandlers};
use organization_domain::ports::acl::platform_roles_acl::PlatformRoles;
use organization_domain::ports::clients::invitation_mailer_client::InvitationMailer;
use organization_domain::ports::repositories::invitation_repository::InvitationRepository;
use organization_domain::ports::repositories::membership_repository::MembershipRepository;
use organization_domain::ports::repositories::organization_repository::OrganizationRepository;
use organization_domain::ports::repositories::organization_roles_repository::OrganizationRolesRepository;
use unit_of_work::UnitOfWork;

/// An invitee's email is PII and the invitation token a credential, so neither is an attribute.
fn span_attributes() -> SpanAttributes<OrganizationCommandGroup> {
    SpanAttributes::new()
        .with(|command: &CreateOrganizationCommand| {
            vec![
                ("organization.name", command.name.clone().into()),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &AcceptInvitationCommand| {
            vec![("user.id", command.user_id.to_string().into())]
        })
        .with(|command: &InviteUserCommand| {
            vec![
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &ResendInvitationCommand| {
            vec![
                ("invitation.id", command.invitation_id.to_string().into()),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &RevokeInvitationCommand| {
            vec![
                ("invitation.id", command.invitation_id.to_string().into()),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &GrantOrganizationRoleCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("organization.role", command.role.as_str().to_owned().into()),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &RevokeOrganizationRoleCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("organization.role", command.role.as_str().to_owned().into()),
            ]
        })
        .with(|command: &LeaveOrganizationCommand| {
            vec![
                ("user.id", command.user_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
            ]
        })
        .with(|command: &RemoveMemberCommand| {
            vec![
                ("target.user.id", command.target_user_id.to_string().into()),
                (
                    "organization.id",
                    command.organization_id.to_string().into(),
                ),
                ("actor.user.id", command.actor_user_id.to_string().into()),
            ]
        })
        .with(|command: &RestoreOrganizationCommand| {
            vec![(
                "organization.id",
                command.organization_id.to_string().into(),
            )]
        })
        .with(|command: &SoftDeleteOrganizationCommand| {
            vec![(
                "organization.id",
                command.organization_id.to_string().into(),
            )]
        })
}

pub struct OrganizationCommandDependencies {
    pub platform_roles: Arc<dyn PlatformRoles>,
    pub organizations: Arc<dyn OrganizationRepository>,
    pub memberships: Arc<dyn MembershipRepository>,
    pub invitations: Arc<dyn InvitationRepository>,
    pub organization_roles: Arc<dyn OrganizationRolesRepository>,
    pub invitation_mailer: Arc<dyn InvitationMailer>,
    pub event_bus: EventBus,
    pub unit_of_work: UnitOfWork,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

type Deps = Arc<OrganizationCommandDependencies>;

/// One clone of the dependencies per handler closure.
fn shared(deps: &Deps) -> impl Fn() -> Deps + use<> {
    let deps = Arc::clone(deps);
    move || Arc::clone(&deps)
}

/// This module's slice of the write-side dispatch surface.
pub fn organization_commands(
    dependencies: OrganizationCommandDependencies,
) -> Dispatcher<OrganizationCommandGroup> {
    let deps: Deps = Arc::new(dependencies);
    let (create, accept, invite, resend, revoke_invitation, grant, revoke_role) = (
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
    );
    let (leave, remove, restore, soft_delete, send) = (
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
        shared(&deps),
    );
    Dispatcher::new(
        handlers_of(OrganizationCommandHandlers {
            create_organization: handler(move |command: CreateOrganizationCommand| {
                let deps = create();
                async move {
                    create_organization_handler(
                        CreateOrganizationDependencies {
                            platform_roles: &*deps.platform_roles,
                            organizations: &*deps.organizations,
                            memberships: &*deps.memberships,
                            organization_roles: &*deps.organization_roles,
                            event_bus: &deps.event_bus,
                            unit_of_work: &deps.unit_of_work,
                            clock: &*deps.clock,
                            crypto: &*deps.crypto,
                        },
                        command,
                    )
                    .await
                }
            }),
            accept_invitation: handler(move |command: AcceptInvitationCommand| {
                let deps = accept();
                async move {
                    accept_invitation_handler(
                        &*deps.platform_roles,
                        &*deps.invitations,
                        &*deps.memberships,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            invite_user: handler(move |command: InviteUserCommand| {
                let deps = invite();
                async move {
                    invite_user_handler(
                        &*deps.invitations,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            resend_invitation: handler(move |command: ResendInvitationCommand| {
                let deps = resend();
                async move {
                    resend_invitation_handler(
                        &*deps.invitations,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            revoke_invitation: handler(move |command: RevokeInvitationCommand| {
                let deps = revoke_invitation();
                async move {
                    revoke_invitation_handler(
                        &*deps.invitations,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            grant_organization_role: handler(move |command: GrantOrganizationRoleCommand| {
                let deps = grant();
                async move {
                    grant_organization_role_handler(
                        &*deps.organization_roles,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        command,
                    )
                    .await
                }
            }),
            revoke_organization_role: handler(move |command: RevokeOrganizationRoleCommand| {
                let deps = revoke_role();
                async move {
                    revoke_organization_role_handler(
                        &*deps.organization_roles,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        command,
                    )
                    .await
                }
            }),
            leave_organization: handler(move |command: LeaveOrganizationCommand| {
                let deps = leave();
                async move {
                    leave_organization_handler(
                        &*deps.memberships,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        command,
                    )
                    .await
                }
            }),
            remove_member: handler(move |command: RemoveMemberCommand| {
                let deps = remove();
                async move {
                    remove_member_handler(
                        &*deps.memberships,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        command,
                    )
                    .await
                }
            }),
            restore_organization: handler(move |command: RestoreOrganizationCommand| {
                let deps = restore();
                async move {
                    restore_organization_handler(
                        &*deps.organizations,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            soft_delete_organization: handler(move |command: SoftDeleteOrganizationCommand| {
                let deps = soft_delete();
                async move {
                    soft_delete_organization_handler(
                        &*deps.organizations,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            send_invitation_email: handler(move |command: SendInvitationEmailCommand| {
                let deps = send();
                async move {
                    send_invitation_email_handler(
                        &*deps.invitations,
                        &*deps.invitation_mailer,
                        command,
                    )
                    .await
                }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
