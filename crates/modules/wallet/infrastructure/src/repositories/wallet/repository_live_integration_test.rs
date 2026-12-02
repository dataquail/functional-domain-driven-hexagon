use database::Database;
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use time::macros::datetime;
use uuid::Uuid;
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::{InsertWalletError, WalletAlreadyExistsForOrganization};
use wallet_domain::wallet::id::WalletId;
use wallet_domain::wallet::root::WalletRoot;
use wallet_domain::wallet::root_ops::{CreateInput, create};
use wallet_domain::wallet::specification::for_organization;

use super::repository_live::WalletRepositoryLive;

const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const OTHER_ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const WALLET: WalletId = WalletId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const OTHER_WALLET: WalletId =
    WalletId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn wallet(id: WalletId) -> WalletRoot {
    create(CreateInput {
        id,
        organization_id: ORGANIZATION,
        now: datetime!(2025-01-01 0:00 UTC),
    })
    .wallet
}

/// The organization row only satisfies the foreign key. Creating it through the organization
/// module would fire its event adapter and create a wallet as a side effect.
async fn seed_organization(database: &Database, id: OrganizationId) {
    database
        .exec(
            r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
               VALUES ($1, 'Acme', now(), now(), null)"#,
            &[&id.into_uuid()],
        )
        .await
        .unwrap();
}

async fn repository() -> (Database, WalletRepositoryLive) {
    let database = integration_database(&["wallet.wallets", "organization.organizations"]).await;
    (database.clone(), WalletRepositoryLive::new(database))
}

#[tokio::test]
async fn insert_persists_the_wallet_and_decodes_it_back_via_find_one() {
    let (database, repository) = repository().await;
    seed_organization(&database, ORGANIZATION).await;

    repository.insert_one(&wallet(WALLET)).await.unwrap();

    let found = repository
        .find_one(&for_organization(ORGANIZATION))
        .await
        .unwrap();
    assert_eq!(found, Some(wallet(WALLET)));
}

#[tokio::test]
async fn insert_fails_wallet_already_exists_for_organization_on_duplicate_organization_id() {
    let (database, repository) = repository().await;
    seed_organization(&database, ORGANIZATION).await;
    repository.insert_one(&wallet(WALLET)).await.unwrap();

    assert_eq!(
        repository
            .insert_one(&wallet(OTHER_WALLET))
            .await
            .unwrap_err()
            .into_expected()
            .unwrap(),
        InsertWalletError::WalletAlreadyExistsForOrganization(WalletAlreadyExistsForOrganization {
            organization_id: ORGANIZATION
        })
    );
}

#[tokio::test]
async fn find_one_returns_none_when_no_wallet_exists_for_the_org() {
    let (_, repository) = repository().await;

    assert_eq!(
        repository
            .find_one(&for_organization(OTHER_ORGANIZATION))
            .await
            .unwrap(),
        None
    );
}
