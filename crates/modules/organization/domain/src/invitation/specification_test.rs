use kernel::ddd::{Criteria, InvitationId, OrganizationId, UserId};
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;

use super::root::InvitationRoot;
use super::root_ops::{AcceptInput, IssueInput, accept, issue, revoke};
use super::specification::{InvitationStatus, is_open, status_at};

fn seed() -> InvitationRoot {
    issue(IssueInput {
        id: InvitationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111)),
        organization_id: OrganizationId::new(Uuid::from_u128(
            0x2222_2222_2222_2222_2222_2222_2222_2222,
        )),
        invitee_email: "alice@example.com".to_owned(),
        token: "tok-abc".to_owned(),
        expires_at: datetime!(2026-01-08 00:00 UTC),
        now: datetime!(2026-01-01 00:00 UTC),
    })
    .invitation
}

#[test]
fn an_issued_invitation_is_open_and_pending_before_expiry() {
    let invitation = seed();

    assert!(is_open().is_satisfied_by(&invitation));
    assert_eq!(
        status_at(&invitation, datetime!(2026-01-02 00:00 UTC)),
        InvitationStatus::Pending
    );
}

#[test]
fn an_open_invitation_past_expiry_reports_expired() {
    assert_eq!(
        status_at(&seed(), datetime!(2026-02-01 00:00 UTC)),
        InvitationStatus::Expired
    );
}

#[test]
fn accepted_and_revoked_invitations_are_not_open() {
    let in_one_day = datetime!(2026-01-02 00:00 UTC);
    let accepted = accept(
        &seed(),
        &AcceptInput {
            user_id: UserId::new(Uuid::from_u128(0x3333_3333_3333_3333_3333_3333_3333_3333)),
            now: in_one_day,
        },
    )
    .unwrap();
    assert!(!is_open().is_satisfied_by(&accepted.invitation));

    let revoked = revoke(&seed(), in_one_day).unwrap();
    assert!(!is_open().is_satisfied_by(&revoked.invitation));
}

#[test]
fn is_open_compiles_to_not_accepted_or_revoked() {
    assert_eq!(
        is_open().criteria(),
        &Criteria::Not(Box::new(Criteria::Or(vec![
            Criteria::IsNotNull {
                field: "acceptedAt"
            },
            Criteria::IsNotNull { field: "revokedAt" },
        ])))
    );
}
