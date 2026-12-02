use async_trait::async_trait;
use database::rows::WalletRow;
use database::{
    Database, DatabaseErrorKind, translate_database_errors, translate_persistence_unavailable,
};
use kernel::ddd::{Defect, Failure, PersistenceUnavailable, Specification};
use platform_infra::database::criteria_to_where;
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::{InsertWalletError, WalletAlreadyExistsForOrganization};
use wallet_domain::wallet::root::WalletRoot;

use super::mapper::{COLUMNS, to_domain, to_persistence};

pub struct WalletRepositoryLive {
    database: Database,
}

impl WalletRepositoryLive {
    pub fn new(database: Database) -> Self {
        Self { database }
    }
}

#[async_trait]
impl WalletRepository for WalletRepositoryLive {
    /// The unique `organization_id` is the only violation with a domain meaning; any other is a
    /// defect.
    #[tracing::instrument(name = "WalletRepository.insertOne", skip_all)]
    async fn insert_one(&self, wallet: &WalletRoot) -> Result<(), Failure<InsertWalletError>> {
        let row = to_persistence(wallet)
            .map_err(|unstorable| Failure::Defect(Defect::new(unstorable)))?;
        let inserted = self
            .database
            .exec(
                "INSERT INTO wallet.wallets (id, organization_id, balance, created_at, updated_at)
                 VALUES ($1, $2, $3, $4, $5)",
                &[
                    &row.id,
                    &row.organization_id,
                    &row.balance,
                    &row.created_at,
                    &row.updated_at,
                ],
            )
            .await;
        match inserted {
            Ok(_) => Ok(()),
            Err(failure) => match translate_persistence_unavailable(failure)? {
                error if error.kind == DatabaseErrorKind::UniqueViolation => {
                    Err(InsertWalletError::from(WalletAlreadyExistsForOrganization {
                        organization_id: wallet.organization_id,
                    })
                    .into())
                }
                error => Err(Failure::Defect(Defect::new(error))),
            },
        }
    }

    /// `LIMIT 1` is safe: the unique `organization_id` leaves at most one wallet per spec used.
    #[tracing::instrument(name = "WalletRepository.findOne", skip_all)]
    async fn find_one(
        &self,
        spec: &Specification<WalletRoot>,
    ) -> Result<Option<WalletRoot>, Failure<PersistenceUnavailable>> {
        let filter = criteria_to_where(spec.criteria(), COLUMNS, 1)
            .map_err(|unmapped| Failure::Defect(Defect::new(unmapped)))?;
        let row: Option<WalletRow> = self
            .database
            .maybe_row(
                &format!("SELECT * FROM wallet.wallets WHERE {} LIMIT 1", filter.text),
                &filter.params(),
            )
            .await
            .map_err(translate_database_errors)?;
        Ok(row.map(to_domain))
    }
}
