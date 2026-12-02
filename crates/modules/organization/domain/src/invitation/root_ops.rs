use kernel::ddd::{InvitationId, OrganizationId, UserId};
use time::OffsetDateTime;

use super::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationExpired,
    InvitationNotAcceptable, InvitationNotOpen, InvitationRevoked as InvitationRevokedError,
};
use super::events::{InvitationAccepted, InvitationIssued, InvitationReissued, InvitationRevoked};
use super::root::InvitationRoot;
use super::specification::{is_accepted, is_expired_at, is_revoked};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome<E> {
    pub invitation: InvitationRoot,
    pub events: Vec<E>,
}

pub struct IssueInput {
    pub id: InvitationId,
    pub organization_id: OrganizationId,
    pub invitee_email: String,
    pub token: String,
    pub expires_at: OffsetDateTime,
    pub now: OffsetDateTime,
}

pub fn issue(input: IssueInput) -> Outcome<InvitationIssued> {
    let invitation = InvitationRoot {
        id: input.id,
        organization_id: input.organization_id,
        invitee_email: input.invitee_email,
        token: input.token,
        expires_at: input.expires_at,
        accepted_at: None,
        revoked_at: None,
        created_at: input.now,
    };
    let event = InvitationIssued {
        invitation_id: invitation.id,
        organization_id: invitation.organization_id,
        invitee_email: invitation.invitee_email.clone(),
    };
    Outcome {
        invitation,
        events: vec![event],
    }
}

pub struct AcceptInput {
    pub user_id: UserId,
    pub now: OffsetDateTime,
}

/// Marks the invitation accepted. The membership acceptance produces is the
/// `invitation_acceptance` domain service's: this aggregate does not reach into another.
pub fn accept(
    invitation: &InvitationRoot,
    input: &AcceptInput,
) -> Result<Outcome<InvitationAccepted>, InvitationNotAcceptable> {
    let invitation_id = invitation.id;
    if is_accepted().is_satisfied_by(invitation) {
        return Err(InvitationNotAcceptable::AlreadyAccepted(
            InvitationAlreadyAccepted { invitation_id },
        ));
    }
    if is_revoked().is_satisfied_by(invitation) {
        return Err(InvitationNotAcceptable::Revoked(InvitationRevokedError {
            invitation_id,
        }));
    }
    if is_expired_at(input.now)(invitation) {
        return Err(InvitationNotAcceptable::Expired(InvitationExpired {
            invitation_id,
        }));
    }
    Ok(Outcome {
        invitation: InvitationRoot {
            accepted_at: Some(input.now),
            revoked_at: None,
            ..invitation.clone()
        },
        events: vec![InvitationAccepted {
            invitation_id,
            organization_id: invitation.organization_id,
            user_id: input.user_id,
        }],
    })
}

fn ensure_open(invitation: &InvitationRoot) -> Result<(), InvitationNotOpen> {
    let invitation_id = invitation.id;
    if is_accepted().is_satisfied_by(invitation) {
        return Err(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted { invitation_id },
        ));
    }
    if is_revoked().is_satisfied_by(invitation) {
        return Err(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked { invitation_id },
        ));
    }
    Ok(())
}

/// An accepted invitation is undone by removing the member, not by revoking it.
pub fn revoke(
    invitation: &InvitationRoot,
    now: OffsetDateTime,
) -> Result<Outcome<InvitationRevoked>, InvitationNotOpen> {
    ensure_open(invitation)?;
    Ok(Outcome {
        invitation: InvitationRoot {
            accepted_at: None,
            revoked_at: Some(now),
            ..invitation.clone()
        },
        events: vec![InvitationRevoked {
            invitation_id: invitation.id,
            organization_id: invitation.organization_id,
        }],
    })
}

pub struct ReissueInput {
    pub token: String,
    pub expires_at: OffsetDateTime,
    pub now: OffsetDateTime,
}

/// Rotates the token and resets the expiry of an open invitation, expired or not.
pub fn reissue(
    invitation: &InvitationRoot,
    input: ReissueInput,
) -> Result<Outcome<InvitationReissued>, InvitationNotOpen> {
    ensure_open(invitation)?;
    Ok(Outcome {
        invitation: InvitationRoot {
            token: input.token,
            expires_at: input.expires_at,
            accepted_at: None,
            revoked_at: None,
            ..invitation.clone()
        },
        events: vec![InvitationReissued {
            invitation_id: invitation.id,
            organization_id: invitation.organization_id,
            invitee_email: invitation.invitee_email.clone(),
        }],
    })
}
