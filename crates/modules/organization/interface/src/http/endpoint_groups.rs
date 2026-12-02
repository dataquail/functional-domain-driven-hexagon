use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use kernel::ports::HasPermissions;
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::accept_invitation::endpoint::accept_invitation_endpoint;
use super::create::endpoint::create_endpoint;
use super::demote_member::endpoint::demote_member_endpoint;
use super::find_all::endpoint::find_all_endpoint;
use super::find_invitations::endpoint::find_invitations_endpoint;
use super::find_members::endpoint::find_members_endpoint;
use super::find_mine::endpoint::find_mine_endpoint;
use super::invite::endpoint::invite_endpoint;
use super::leave::endpoint::leave_endpoint;
use super::promote_member::endpoint::promote_member_endpoint;
use super::remove_member::endpoint::remove_member_endpoint;
use super::resend_invitation::endpoint::resend_invitation_endpoint;
use super::restore::endpoint::restore_endpoint;
use super::revoke_invitation::endpoint::revoke_invitation_endpoint;
use super::soft_delete::endpoint::soft_delete_endpoint;

/// The `organization`, `organizationAdmin` and `invitations` groups: authenticated, and
/// authorized per endpoint against the `organization` and `organizationCollection` resources.
pub fn organization_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    HasPermissions: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let group = "organization";
    let router = route(
        router,
        endpoint(group, "findMine")?,
        "OrganizationLive.findMine",
        find_mine_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "create")?,
        "OrganizationLive.create",
        create_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "softDelete")?,
        "OrganizationLive.softDelete",
        soft_delete_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "restore")?,
        "OrganizationLive.restore",
        restore_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "inviteUser")?,
        "OrganizationLive.inviteUser",
        invite_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "revokeInvitation")?,
        "OrganizationLive.revokeInvitation",
        revoke_invitation_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "findInvitations")?,
        "OrganizationLive.findInvitations",
        find_invitations_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "resendInvitation")?,
        "OrganizationLive.resendInvitation",
        resend_invitation_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "removeMember")?,
        "OrganizationLive.removeMember",
        remove_member_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "findMembers")?,
        "OrganizationLive.findMembers",
        find_members_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "promoteMember")?,
        "OrganizationLive.promoteMember",
        promote_member_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "demoteMember")?,
        "OrganizationLive.demoteMember",
        demote_member_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "leave")?,
        "OrganizationLive.leave",
        leave_endpoint,
    );
    let router = route(
        router,
        endpoint("organizationAdmin", "findAll")?,
        "OrganizationAdminLive.findAll",
        find_all_endpoint,
    );
    Ok(route(
        router,
        endpoint("invitations", "accept")?,
        "OrganizationLive.acceptInvitation",
        accept_invitation_endpoint,
    ))
}
