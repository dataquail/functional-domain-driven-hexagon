use kernel::ddd::{OrganizationId, UserId};
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::events::{MembershipCreated, MembershipRevoked};
use super::root_ops::{CreateInput, create, revoke};

const NOW: OffsetDateTime = datetime!(2026-01-01 00:00 UTC);

fn user_id() -> UserId {
    UserId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa))
}

fn organization_id() -> OrganizationId {
    OrganizationId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb))
}

fn input() -> CreateInput {
    CreateInput {
        user_id: user_id(),
        organization_id: organization_id(),
        now: NOW,
    }
}

#[test]
fn create_sets_user_id_organization_id_created_at() {
    let membership = create(input()).membership;

    assert_eq!(membership.user_id, user_id());
    assert_eq!(membership.organization_id, organization_id());
    assert_eq!(membership.created_at, NOW);
}

#[test]
fn create_emits_membership_created() {
    assert_eq!(
        create(input()).events,
        vec![MembershipCreated {
            user_id: user_id(),
            organization_id: organization_id()
        }]
    );
}

#[test]
fn revoke_emits_membership_revoked() {
    let membership = create(input()).membership;

    assert_eq!(
        revoke(&membership),
        vec![MembershipRevoked {
            user_id: user_id(),
            organization_id: organization_id()
        }]
    );
}
