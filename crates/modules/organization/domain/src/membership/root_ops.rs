use kernel::ddd::{OrganizationId, UserId};
use time::OffsetDateTime;

use super::events::{MembershipCreated, MembershipRevoked};
use super::root::MembershipRoot;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    pub membership: MembershipRoot,
    pub events: Vec<MembershipCreated>,
}

pub struct CreateInput {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> Outcome {
    let membership = MembershipRoot {
        user_id: input.user_id,
        organization_id: input.organization_id,
        created_at: input.now,
    };
    let event = MembershipCreated {
        user_id: membership.user_id,
        organization_id: membership.organization_id,
    };
    Outcome {
        membership,
        events: vec![event],
    }
}

/// Event-only: the row is deleted by the repository, so there is no state left to return.
pub fn revoke(membership: &MembershipRoot) -> Vec<MembershipRevoked> {
    vec![MembershipRevoked {
        user_id: membership.user_id,
        organization_id: membership.organization_id,
    }]
}
