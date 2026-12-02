use kernel::ddd::{InvitationId, OrganizationId, UserId};
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::domain_service::{AcceptanceEvent, accept};
use crate::invitation::errors::{
    InvitationAlreadyAccepted, InvitationNotAcceptable, InvitationRevoked,
};
use crate::invitation::events::InvitationAccepted;
use crate::invitation::root::InvitationRoot;
use crate::invitation::root_ops::{AcceptInput, IssueInput, issue, revoke};
use crate::membership::events::MembershipCreated;

const IN_ONE_DAY: OffsetDateTime = datetime!(2026-01-02 00:00 UTC);

fn invitation_id() -> InvitationId {
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333))
}

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: invitation_id(),
        organization_id: organization_id(),
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: datetime!(2026-01-08 00:00 UTC),
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .invitation
}

fn input() -> AcceptInput {
    AcceptInput {
        user_id: user_id(),
        now: IN_ONE_DAY,
    }
}

#[test]
fn accepts_the_invitation_produces_the_membership_and_emits_both_events() {
    let outcome = accept(&seed(), &input()).unwrap();

    assert_eq!(outcome.invitation.accepted_at, Some(IN_ONE_DAY));
    assert_eq!(outcome.membership.user_id, user_id());
    assert_eq!(outcome.membership.organization_id, organization_id());
    assert_eq!(
        outcome.events,
        vec![
            AcceptanceEvent::InvitationAccepted(InvitationAccepted {
                invitation_id: invitation_id(),
                organization_id: organization_id(),
                user_id: user_id(),
            }),
            AcceptanceEvent::MembershipCreated(MembershipCreated {
                user_id: user_id(),
                organization_id: organization_id(),
            }),
        ]
    );
}

#[test]
fn propagates_the_invitations_failure_and_produces_no_membership() {
    let accepted = accept(&seed(), &input()).unwrap();

    assert_eq!(
        accept(&accepted.invitation, &input()),
        Err(InvitationNotAcceptable::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn propagates_invitation_revoked() {
    let revoked = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        accept(&revoked.invitation, &input()),
        Err(InvitationNotAcceptable::Revoked(InvitationRevoked {
            invitation_id: invitation_id()
        }))
    );
}
