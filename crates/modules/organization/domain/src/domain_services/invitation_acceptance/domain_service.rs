use crate::invitation::errors::InvitationNotAcceptable;
use crate::invitation::events::InvitationAccepted;
use crate::invitation::root::InvitationRoot;
use crate::invitation::root_ops::{self as invitation_ops, AcceptInput};
use crate::membership::events::MembershipCreated;
use crate::membership::root::MembershipRoot;
use crate::membership::root_ops::{self as membership_ops, CreateInput};

/// The two events acceptance emits, in the order they are dispatched under one unit of work.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AcceptanceEvent {
    InvitationAccepted(InvitationAccepted),
    MembershipCreated(MembershipCreated),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcceptanceOutcome {
    pub invitation: InvitationRoot,
    pub membership: MembershipRoot,
    pub events: Vec<AcceptanceEvent>,
}

/// Accepting an invitation makes the invitee a member: the invitation's own guarded transition,
/// then the membership it produces.
pub fn accept(
    invitation: &InvitationRoot,
    input: &AcceptInput,
) -> Result<AcceptanceOutcome, InvitationNotAcceptable> {
    let accepted = invitation_ops::accept(invitation, input)?;
    let created = membership_ops::create(CreateInput {
        user_id: input.user_id,
        organization_id: invitation.organization_id,
        now: input.now,
    });
    let events = accepted
        .events
        .into_iter()
        .map(AcceptanceEvent::InvitationAccepted)
        .chain(
            created
                .events
                .into_iter()
                .map(AcceptanceEvent::MembershipCreated),
        )
        .collect();
    Ok(AcceptanceOutcome {
        invitation: accepted.invitation,
        membership: created.membership,
        events,
    })
}
