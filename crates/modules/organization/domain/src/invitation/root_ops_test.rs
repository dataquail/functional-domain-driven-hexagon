use kernel::ddd::{InvitationId, OrganizationId, UserId};
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::errors::{
    InvitationAlreadyAccepted, InvitationAlreadyRevoked, InvitationExpired,
    InvitationNotAcceptable, InvitationNotOpen, InvitationRevoked as InvitationRevokedError,
};
use super::events::{InvitationAccepted, InvitationIssued, InvitationReissued, InvitationRevoked};
use super::root::InvitationRoot;
use super::root_ops::{AcceptInput, IssueInput, ReissueInput, accept, issue, reissue, revoke};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);
const IN_ONE_DAY: OffsetDateTime = datetime!(2026-01-02 00:00 UTC);
const IN_ONE_WEEK: OffsetDateTime = datetime!(2026-01-08 00:00 UTC);
const NEW_EXPIRY: OffsetDateTime = datetime!(2026-01-15 00:00 UTC);

fn invitation_id() -> InvitationId {
    InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222))
}

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333))
}

fn inputs() -> IssueInput {
    IssueInput {
        id: invitation_id(),
        organization_id: organization_id(),
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: IN_ONE_WEEK,
        now: NOW,
    }
}

fn seed() -> InvitationRoot {
    issue(inputs()).invitation
}

fn accept_input(now: OffsetDateTime) -> AcceptInput {
    AcceptInput {
        user_id: user_id(),
        now,
    }
}

fn fresh_token(now: OffsetDateTime) -> ReissueInput {
    ReissueInput {
        token: "tok-fresh".to_owned(),
        expires_at: NEW_EXPIRY,
        now,
    }
}

#[test]
fn issue_constructs_a_pending_invitation_and_emits_invitation_issued() {
    let outcome = issue(inputs());

    assert_eq!(outcome.invitation.id, invitation_id());
    assert_eq!(outcome.invitation.organization_id, organization_id());
    assert_eq!(outcome.invitation.invitee_email, "alice@example.com");
    assert_eq!(outcome.invitation.token, "tok-abc");
    assert_eq!(outcome.invitation.accepted_at, None);
    assert_eq!(outcome.invitation.revoked_at, None);
    assert_eq!(
        outcome.events,
        vec![InvitationIssued {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            invitee_email: "alice@example.com".to_owned()
        }]
    );
}

#[test]
fn accept_sets_accepted_at_and_emits_invitation_accepted_membership_is_the_domain_services_job() {
    let outcome = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(outcome.invitation.accepted_at, Some(IN_ONE_DAY));
    assert_eq!(
        outcome.events,
        vec![InvitationAccepted {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            user_id: user_id()
        }]
    );
}

#[test]
fn accept_fails_invitation_already_accepted_when_accepted_twice() {
    let first = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        accept(&first.invitation, &accept_input(IN_ONE_DAY)),
        Err(InvitationNotAcceptable::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn accept_fails_invitation_revoked_when_the_invitation_was_revoked() {
    let revoked = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        accept(&revoked.invitation, &accept_input(IN_ONE_DAY)),
        Err(InvitationNotAcceptable::Revoked(InvitationRevokedError {
            invitation_id: invitation_id()
        }))
    );
}

#[test]
fn accept_fails_invitation_expired_when_now_is_past_expires_at() {
    assert_eq!(
        accept(&seed(), &accept_input(datetime!(2026-01-09 00:00 UTC))),
        Err(InvitationNotAcceptable::Expired(InvitationExpired {
            invitation_id: invitation_id()
        }))
    );
}

#[test]
fn revoke_sets_revoked_at_and_emits_invitation_revoked() {
    let outcome = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(outcome.invitation.revoked_at, Some(IN_ONE_DAY));
    assert_eq!(
        outcome.events,
        vec![InvitationRevoked {
            invitation_id: invitation_id(),
            organization_id: organization_id()
        }]
    );
}

#[test]
fn revoke_fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let accepted = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        revoke(&accepted.invitation, IN_ONE_DAY),
        Err(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn revoke_fails_invitation_already_revoked_on_a_second_revoke() {
    let first = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        revoke(&first.invitation, IN_ONE_DAY),
        Err(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn reissue_rotates_the_token_resets_the_expiry_and_emits_invitation_reissued() {
    let outcome = reissue(&seed(), fresh_token(IN_ONE_DAY)).unwrap();

    assert_eq!(outcome.invitation.token, "tok-fresh");
    assert_eq!(outcome.invitation.expires_at, NEW_EXPIRY);
    assert_eq!(outcome.invitation.accepted_at, None);
    assert_eq!(outcome.invitation.revoked_at, None);
    assert_eq!(
        outcome.events,
        vec![InvitationReissued {
            invitation_id: invitation_id(),
            organization_id: organization_id(),
            invitee_email: "alice@example.com".to_owned()
        }]
    );
}

#[test]
fn reissue_re_issues_an_expired_but_open_invitation() {
    assert!(reissue(&seed(), fresh_token(datetime!(2026-02-01 00:00 UTC))).is_ok());
}

#[test]
fn reissue_fails_invitation_already_accepted_when_the_invitation_was_accepted() {
    let accepted = accept(&seed(), &accept_input(IN_ONE_DAY)).unwrap();

    assert_eq!(
        reissue(&accepted.invitation, fresh_token(IN_ONE_DAY)),
        Err(InvitationNotOpen::AlreadyAccepted(
            InvitationAlreadyAccepted {
                invitation_id: invitation_id()
            }
        ))
    );
}

#[test]
fn reissue_fails_invitation_already_revoked_when_the_invitation_was_revoked() {
    let revoked = revoke(&seed(), IN_ONE_DAY).unwrap();

    assert_eq!(
        reissue(&revoked.invitation, fresh_token(IN_ONE_DAY)),
        Err(InvitationNotOpen::AlreadyRevoked(
            InvitationAlreadyRevoked {
                invitation_id: invitation_id()
            }
        ))
    );
}
