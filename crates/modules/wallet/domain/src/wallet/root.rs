use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::id::WalletId;

/// `balance` is a JavaScript number on the TypeScript side, so it is an `f64` here; the store
/// keeps whole units in a `bigint`.
#[derive(Debug, Clone, PartialEq)]
pub struct WalletRoot {
    pub id: WalletId,
    pub organization_id: OrganizationId,
    pub balance: f64,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}
