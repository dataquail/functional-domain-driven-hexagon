use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use time::macros::datetime;
use uuid::Uuid;
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::{InsertWalletError, WalletAlreadyExistsForOrganization};
use wallet_domain::wallet::id::WalletId;
use wallet_domain::wallet::root::WalletRoot;
use wallet_domain::wallet::root_ops::{CreateInput, create};
use wallet_domain::wallet::specification::for_organization;

use super::repository_fake::WalletRepositoryFake;

const ACME: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));
const BETA: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x2222_2222_2222_2222_2222_2222_2222_2222));
const WALLET_A: WalletId =
    WalletId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const WALLET_B: WalletId =
    WalletId::new(Uuid::from_u128(0xbbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb_bbbb));

fn wallet(id: WalletId, organization_id: OrganizationId) -> WalletRoot {
    create(CreateInput {
        id,
        organization_id,
        now: datetime!(2025-01-01 0:00 UTC),
    })
    .wallet
}

#[tokio::test]
async fn insert_stores_a_wallet_and_makes_it_findable_by_organization_id() {
    let repository = WalletRepositoryFake::new();
    repository
        .insert_one(&wallet(WALLET_A, ACME))
        .await
        .unwrap();

    let found = repository
        .find_one(&for_organization(ACME))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        (found.id, found.organization_id, found.balance),
        (WALLET_A, ACME, 0.0)
    );
}

#[tokio::test]
async fn insert_fails_wallet_already_exists_for_organization_when_a_wallet_already_exists_for_the_org()
 {
    let repository = WalletRepositoryFake::new();
    repository
        .insert_one(&wallet(WALLET_A, ACME))
        .await
        .unwrap();

    assert_eq!(
        repository
            .insert_one(&wallet(WALLET_B, ACME))
            .await
            .unwrap_err()
            .into_expected()
            .unwrap(),
        InsertWalletError::WalletAlreadyExistsForOrganization(WalletAlreadyExistsForOrganization {
            organization_id: ACME
        })
    );
}

#[tokio::test]
async fn insert_allows_different_organizations_to_each_have_their_own_wallet() {
    let repository = WalletRepositoryFake::new();
    repository
        .insert_one(&wallet(WALLET_A, ACME))
        .await
        .unwrap();
    repository
        .insert_one(&wallet(WALLET_B, BETA))
        .await
        .unwrap();

    let id_of = |found: Option<WalletRoot>| found.map(|wallet| wallet.id);
    assert_eq!(
        id_of(repository.find_one(&for_organization(ACME)).await.unwrap()),
        Some(WALLET_A)
    );
    assert_eq!(
        id_of(repository.find_one(&for_organization(BETA)).await.unwrap()),
        Some(WALLET_B)
    );
}

#[tokio::test]
async fn find_one_returns_none_when_no_wallet_exists_for_the_org() {
    let repository = WalletRepositoryFake::new();

    assert_eq!(
        repository.find_one(&for_organization(ACME)).await.unwrap(),
        None
    );
}

#[tokio::test]
async fn each_instance_gets_its_own_store() {
    let first = WalletRepositoryFake::new();
    first.insert_one(&wallet(WALLET_A, ACME)).await.unwrap();
    assert!(
        first
            .find_one(&for_organization(ACME))
            .await
            .unwrap()
            .is_some()
    );

    let second = WalletRepositoryFake::new();
    assert_eq!(
        second.find_one(&for_organization(ACME)).await.unwrap(),
        None
    );
}
