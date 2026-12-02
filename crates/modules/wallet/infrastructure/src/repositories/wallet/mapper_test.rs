use database::rows::WalletRow;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use uuid::Uuid;

use super::mapper::{UnstorableBalance, to_domain, to_persistence};

fn row(balance: i64) -> WalletRow {
    WalletRow {
        id: Uuid::from_u128(1),
        organization_id: Uuid::from_u128(2),
        balance,
        created_at: OffsetDateTime::UNIX_EPOCH,
        updated_at: OffsetDateTime::UNIX_EPOCH,
    }
}

#[test]
fn a_row_round_trips() {
    assert_eq!(to_persistence(&to_domain(row(250))), Ok(row(250)));
}

#[test]
fn a_balance_with_a_fraction_has_no_row() {
    let mut wallet = to_domain(row(0));
    wallet.balance = 0.5;

    assert_eq!(
        to_persistence(&wallet),
        Err(UnstorableBalance {
            wallet_id: wallet.id,
            balance: 0.5,
        })
    );
}

#[test]
fn a_balance_past_the_bigint_range_has_no_row() {
    let mut wallet = to_domain(row(0));
    wallet.balance = 1e19;

    assert!(to_persistence(&wallet).is_err());
}
