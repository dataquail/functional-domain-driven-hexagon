use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::id::TodoId;

/// Every todo belongs to exactly one organization; the repository requires it on every read and
/// mutation, so a todo in another organization reads as absent.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TodoRoot {
    pub id: TodoId,
    pub organization_id: OrganizationId,
    pub title: String,
    pub completed: bool,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
