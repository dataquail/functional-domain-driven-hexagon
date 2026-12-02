use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::OffsetDateTime;
use time::macros::datetime;
use uuid::Uuid;

use super::errors::{DebitWalletError, WalletInsufficientFunds, WalletInvalidAmount};
use super::events::{WalletCreated, WalletCredited, WalletDebited};
use super::id::WalletId;
use super::root::WalletRoot;
use super::root_ops::{AmountInput, CreateInput, create, credit, debit};

const WALLET: WalletId = WalletId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const NOW: OffsetDateTime = datetime!(2025-01-01 0:00 UTC);
const LATER: OffsetDateTime = datetime!(2025-02-01 0:00 UTC);

fn fresh() -> WalletRoot {
    create(CreateInput {
        id: WALLET,
        organization_id: ORGANIZATION,
        now: NOW,
    })
    .wallet
}

fn funded() -> WalletRoot {
    credit(
        &fresh(),
        AmountInput {
            amount: 100.0,
            now: NOW,
        },
    )
    .unwrap()
    .wallet
}

fn amount(amount: f64) -> AmountInput {
    AmountInput { amount, now: LATER }
}

fn invalid(amount: f64) -> WalletInvalidAmount {
    WalletInvalidAmount {
        wallet_id: WALLET,
        amount,
    }
}

#[test]
fn create_constructs_a_wallet_with_balance_0_and_the_given_ids_and_timestamps() {
    assert_eq!(
        fresh(),
        WalletRoot {
            id: WALLET,
            organization_id: ORGANIZATION,
            balance: 0.0,
            created_at: NOW,
            updated_at: NOW,
        }
    );
}

#[test]
fn create_emits_exactly_one_wallet_created_event_carrying_the_wallet_and_organization_ids() {
    let outcome = create(CreateInput {
        id: WALLET,
        organization_id: ORGANIZATION,
        now: NOW,
    });

    assert_eq!(
        outcome.events,
        vec![WalletCreated {
            wallet_id: WALLET,
            organization_id: ORGANIZATION,
        }]
    );
}

#[test]
fn credit_increases_balance_by_amount_and_emits_wallet_credited_with_the_new_balance() {
    let outcome = credit(&fresh(), amount(100.0)).unwrap();

    assert_eq!(
        (outcome.wallet.balance, outcome.wallet.updated_at),
        (100.0, LATER)
    );
    assert_eq!(
        outcome.events,
        vec![WalletCredited {
            wallet_id: WALLET,
            amount: 100.0,
            new_balance: 100.0,
        }]
    );
}

#[test]
fn credit_rejects_zero_or_negative_amounts() {
    assert_eq!(credit(&fresh(), amount(0.0)), Err(invalid(0.0)));
    assert_eq!(credit(&fresh(), amount(-10.0)), Err(invalid(-10.0)));
}

#[test]
fn credit_rejects_non_finite_amounts_nan_and_infinity() {
    assert!(credit(&fresh(), amount(f64::NAN)).is_err());
    assert_eq!(
        credit(&fresh(), amount(f64::INFINITY)),
        Err(invalid(f64::INFINITY))
    );
}

#[test]
fn debit_decreases_balance_by_amount_and_emits_wallet_debited_with_the_new_balance() {
    let outcome = debit(&funded(), amount(30.0)).unwrap();

    assert_eq!(
        (outcome.wallet.balance, outcome.wallet.updated_at),
        (70.0, LATER)
    );
    assert_eq!(
        outcome.events,
        vec![WalletDebited {
            wallet_id: WALLET,
            amount: 30.0,
            new_balance: 70.0,
        }]
    );
}

#[test]
fn debit_rejects_a_debit_that_would_overdraft() {
    assert_eq!(
        debit(&funded(), amount(101.0)),
        Err(DebitWalletError::WalletInsufficientFunds(
            WalletInsufficientFunds {
                wallet_id: WALLET,
                balance: 100.0,
                attempted_debit: 101.0,
            }
        ))
    );
}

#[test]
fn debit_allows_debiting_the_exact_balance() {
    assert_eq!(debit(&funded(), amount(100.0)).unwrap().wallet.balance, 0.0);
}

#[test]
fn debit_rejects_zero_or_negative_amounts() {
    assert_eq!(
        debit(&funded(), amount(0.0)),
        Err(DebitWalletError::WalletInvalidAmount(invalid(0.0)))
    );
    assert_eq!(
        debit(&funded(), amount(-1.0)),
        Err(DebitWalletError::WalletInvalidAmount(invalid(-1.0)))
    );
}

#[test]
fn debit_rejects_a_debit_from_a_freshly_created_wallet() {
    assert!(matches!(
        debit(&fresh(), amount(1.0)),
        Err(DebitWalletError::WalletInsufficientFunds(_))
    ));
}

#[test]
fn credit_and_debit_return_new_wallets_without_mutating_the_input() {
    let wallet = fresh();

    let _ = credit(&wallet, amount(50.0));
    let _ = debit(&wallet, amount(10.0));

    assert_eq!(wallet, fresh());
}
