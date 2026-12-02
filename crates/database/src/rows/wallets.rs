use time::OffsetDateTime;
use uuid::Uuid;

#[derive(Clone, Debug, PartialEq)]
pub struct WalletRow {
    pub id: Uuid,
    pub organization_id: Uuid,
    pub balance: i64,
    pub created_at: OffsetDateTime,
    pub updated_at: OffsetDateTime,
}

crate::impl_from_row!(WalletRow {
    id,
    organization_id,
    balance,
    created_at,
    updated_at
});
