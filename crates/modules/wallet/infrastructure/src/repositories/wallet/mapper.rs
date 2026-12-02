use database::rows::WalletRow;
use kernel::ddd::OrganizationId;
use platform_infra::database::ColumnMap;
use wallet_domain::wallet::id::WalletId;
use wallet_domain::wallet::root::WalletRoot;

pub const COLUMNS: &ColumnMap = &[("id", "id"), ("organizationId", "organization_id")];

/// The column is a `bigint`: a balance with a fraction, or beyond it, has no row.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
#[error("wallet {wallet_id} balance {balance} does not fit a bigint column")]
pub struct UnstorableBalance {
    pub wallet_id: WalletId,
    pub balance: f64,
}

/// 2^63, the first whole value past `i64::MAX`.
const BIGINT_BOUND: f64 = 9_223_372_036_854_775_808.0;

pub fn to_domain(row: WalletRow) -> WalletRoot {
    WalletRoot {
        id: WalletId::new(row.id),
        organization_id: OrganizationId::new(row.organization_id),
        balance: row.balance as f64,
        created_at: row.created_at,
        updated_at: row.updated_at,
    }
}

pub fn to_persistence(wallet: &WalletRoot) -> Result<WalletRow, UnstorableBalance> {
    let storable = wallet.balance.fract() == 0.0
        && wallet.balance >= -BIGINT_BOUND
        && wallet.balance < BIGINT_BOUND;
    if !storable {
        return Err(UnstorableBalance {
            wallet_id: wallet.id,
            balance: wallet.balance,
        });
    }
    Ok(WalletRow {
        id: wallet.id.into_uuid(),
        organization_id: wallet.organization_id.into_uuid(),
        balance: wallet.balance as i64,
        created_at: wallet.created_at,
        updated_at: wallet.updated_at,
    })
}
