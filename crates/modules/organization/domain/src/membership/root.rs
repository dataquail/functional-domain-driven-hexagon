use kernel::ddd::{OrganizationId, UserId};
use time::OffsetDateTime;

/// A user's presence in an organization, identified by the pair. Uniqueness is the table's key
/// and revoking is a delete, so the root carries no state to guard.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MembershipRoot {
    pub user_id: UserId,
    pub organization_id: OrganizationId,
    pub created_at: OffsetDateTime,
}
