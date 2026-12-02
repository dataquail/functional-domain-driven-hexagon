use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

/// `deleted_at` is the soft-delete tombstone: `None` is active, `soft_delete` sets it and
/// `restore` clears it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OrganizationRoot {
    pub id: OrganizationId,
    pub name: String,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
    pub deleted_at: Option<OffsetDateTime>,
}
