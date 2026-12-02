use kernel::ddd::{Field, InvitationId, OrganizationId, Spec, Specification};
use time::OffsetDateTime;

use super::root::InvitationRoot;

pub const ID: Field<InvitationRoot, InvitationId> = Field::new("id", |inv| &inv.id);
pub const TOKEN: Field<InvitationRoot, String> = Field::new("token", |inv| &inv.token);
pub const ORGANIZATION_ID: Field<InvitationRoot, OrganizationId> =
    Field::new("organizationId", |inv| &inv.organization_id);
pub const INVITEE_EMAIL: Field<InvitationRoot, String> =
    Field::new("inviteeEmail", |inv| &inv.invitee_email);
pub const ACCEPTED_AT: Field<InvitationRoot, Option<OffsetDateTime>> =
    Field::new("acceptedAt", |inv| &inv.accepted_at);
pub const REVOKED_AT: Field<InvitationRoot, Option<OffsetDateTime>> =
    Field::new("revokedAt", |inv| &inv.revoked_at);

pub fn with_id(id: InvitationId) -> Specification<InvitationRoot> {
    Spec::eq(ID, id)
}

pub fn with_token(token: impl Into<String>) -> Specification<InvitationRoot> {
    Spec::eq(TOKEN, token.into())
}

pub fn for_organization(organization_id: OrganizationId) -> Specification<InvitationRoot> {
    Spec::eq(ORGANIZATION_ID, organization_id)
}

pub fn with_invitee_email(invitee_email: impl Into<String>) -> Specification<InvitationRoot> {
    Spec::eq(INVITEE_EMAIL, invitee_email.into())
}

pub fn is_accepted() -> Specification<InvitationRoot> {
    Spec::is_not_null(ACCEPTED_AT)
}

pub fn is_revoked() -> Specification<InvitationRoot> {
    Spec::is_not_null(REVOKED_AT)
}

/// Neither accepted nor revoked: the set invite-again and resend re-issue.
pub fn is_open() -> Specification<InvitationRoot> {
    Spec::not(Spec::or([is_accepted(), is_revoked()]))
}

/// Evaluation only: a time comparison has no `Criteria` node, and no repository filters by expiry.
pub fn is_expired_at(now: OffsetDateTime) -> impl Fn(&InvitationRoot) -> bool {
    move |invitation| invitation.expires_at <= now
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InvitationStatus {
    Pending,
    Expired,
}

/// The display status of an open invitation; accepted and revoked ones are filtered out first.
pub fn status_at(invitation: &InvitationRoot, now: OffsetDateTime) -> InvitationStatus {
    if is_expired_at(now)(invitation) {
        InvitationStatus::Expired
    } else {
        InvitationStatus::Pending
    }
}
