use kernel::ddd::OrganizationId;
use time::OffsetDateTime;

use super::errors::{DebitWalletError, WalletInsufficientFunds, WalletInvalidAmount};
use super::events::{WalletCreated, WalletCredited, WalletDebited};
use super::id::WalletId;
use super::root::WalletRoot;

#[derive(Debug, Clone, PartialEq)]
pub struct Outcome<E> {
    pub wallet: WalletRoot,
    pub events: Vec<E>,
}

pub struct CreateInput {
    pub id: WalletId,
    pub organization_id: OrganizationId,
    pub now: OffsetDateTime,
}

pub fn create(input: CreateInput) -> Outcome<WalletCreated> {
    let wallet = WalletRoot {
        id: input.id,
        organization_id: input.organization_id,
        balance: 0.0,
        created_at: input.now,
        updated_at: input.now,
    };
    let event = WalletCreated {
        wallet_id: wallet.id,
        organization_id: wallet.organization_id,
    };
    Outcome {
        wallet,
        events: vec![event],
    }
}

pub struct AmountInput {
    pub amount: f64,
    pub now: OffsetDateTime,
}

/// The invariant both ops guard: an amount is finite and positive.
fn require_valid_amount(wallet: &WalletRoot, amount: f64) -> Result<(), WalletInvalidAmount> {
    if amount.is_finite() && amount > 0.0 {
        Ok(())
    } else {
        Err(WalletInvalidAmount {
            wallet_id: wallet.id,
            amount,
        })
    }
}

fn with_balance(wallet: &WalletRoot, balance: f64, now: OffsetDateTime) -> WalletRoot {
    WalletRoot {
        balance,
        updated_at: now,
        ..wallet.clone()
    }
}

pub fn credit(
    wallet: &WalletRoot,
    input: AmountInput,
) -> Result<Outcome<WalletCredited>, WalletInvalidAmount> {
    require_valid_amount(wallet, input.amount)?;
    let new_balance = wallet.balance + input.amount;
    Ok(Outcome {
        wallet: with_balance(wallet, new_balance, input.now),
        events: vec![WalletCredited {
            wallet_id: wallet.id,
            amount: input.amount,
            new_balance,
        }],
    })
}

/// The balance never goes negative: a debit larger than it is refused, an equal one drains it.
pub fn debit(
    wallet: &WalletRoot,
    input: AmountInput,
) -> Result<Outcome<WalletDebited>, DebitWalletError> {
    require_valid_amount(wallet, input.amount)?;
    if input.amount > wallet.balance {
        return Err(WalletInsufficientFunds {
            wallet_id: wallet.id,
            balance: wallet.balance,
            attempted_debit: input.amount,
        }
        .into());
    }
    let new_balance = wallet.balance - input.amount;
    Ok(Outcome {
        wallet: with_balance(wallet, new_balance, input.now),
        events: vec![WalletDebited {
            wallet_id: wallet.id,
            amount: input.amount,
            new_balance,
        }],
    })
}
