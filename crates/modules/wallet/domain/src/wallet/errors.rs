use kernel::ddd::{OrganizationId, PersistenceUnavailable};
use serde::{Deserialize, Serialize};

use super::events::js_number;
use super::id::WalletId;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("WalletAlreadyExistsForOrganization: {organization_id}")]
pub struct WalletAlreadyExistsForOrganization {
    pub organization_id: OrganizationId,
}

impl WalletAlreadyExistsForOrganization {
    pub const TAG: &'static str = "WalletAlreadyExistsForOrganization";
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("WalletNotFound: {wallet_id}")]
pub struct WalletNotFound {
    pub wallet_id: WalletId,
}

impl WalletNotFound {
    pub const TAG: &'static str = "WalletNotFound";
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("WalletInsufficientFunds: {wallet_id} holds {balance}, cannot debit {attempted_debit}")]
pub struct WalletInsufficientFunds {
    pub wallet_id: WalletId,
    #[serde(with = "js_number")]
    pub balance: f64,
    #[serde(with = "js_number")]
    pub attempted_debit: f64,
}

impl WalletInsufficientFunds {
    pub const TAG: &'static str = "WalletInsufficientFunds";
}

/// `amount` may be NaN or infinite: those are among the amounts this error reports.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "camelCase")]
#[error("WalletInvalidAmount: {wallet_id} cannot move {amount}")]
pub struct WalletInvalidAmount {
    pub wallet_id: WalletId,
    #[serde(with = "js_number")]
    pub amount: f64,
}

impl WalletInvalidAmount {
    pub const TAG: &'static str = "WalletInvalidAmount";
}

/// What `debit` may fail with.
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum DebitWalletError {
    #[error(transparent)]
    WalletInvalidAmount(WalletInvalidAmount),
    #[error(transparent)]
    WalletInsufficientFunds(WalletInsufficientFunds),
}

impl From<WalletInvalidAmount> for DebitWalletError {
    fn from(error: WalletInvalidAmount) -> Self {
        Self::WalletInvalidAmount(error)
    }
}

impl From<WalletInsufficientFunds> for DebitWalletError {
    fn from(error: WalletInsufficientFunds) -> Self {
        Self::WalletInsufficientFunds(error)
    }
}

/// What `insert_one` may fail with: the unique organization is the create handler's idempotency
/// guard.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InsertWalletError {
    #[error(transparent)]
    WalletAlreadyExistsForOrganization(WalletAlreadyExistsForOrganization),
    #[error(transparent)]
    PersistenceUnavailable(PersistenceUnavailable),
}

impl From<WalletAlreadyExistsForOrganization> for InsertWalletError {
    fn from(error: WalletAlreadyExistsForOrganization) -> Self {
        Self::WalletAlreadyExistsForOrganization(error)
    }
}

impl From<PersistenceUnavailable> for InsertWalletError {
    fn from(error: PersistenceUnavailable) -> Self {
        Self::PersistenceUnavailable(error)
    }
}
