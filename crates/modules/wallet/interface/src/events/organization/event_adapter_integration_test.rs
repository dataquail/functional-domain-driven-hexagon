use std::sync::Arc;

use async_trait::async_trait;
use contracts::organization::{CreateOrganizationPayload, CreateOrganizationResponse};
use cqrs::{AnyEvent, Defect, Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::{Failure, OrganizationId, PersistenceUnavailable, Specification};
use kernel::testing::{CryptoFake, FixedClock};
use platform_infra::cqrs_runtime::{CqrsRuntime, CqrsRuntimeOptions};
use pretty_assertions::assert_eq;
use test_support::integration::integration_database;
use test_support::server::ServerSuite;
use uuid::Uuid;
use wallet_application::commands::create_wallet::command::CreateWalletCommand;
use wallet_application::commands::create_wallet::handler::create_wallet_handler;
use wallet_application::commands::{WalletCommandGroup, WalletCommandHandlers};
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;
use wallet_domain::wallet::errors::InsertWalletError;
use wallet_domain::wallet::root::WalletRoot;
use wallet_imports::organization_access_domain_events::OrganizationCreated;
use wallet_infrastructure::repositories::wallet::repository_live::WalletRepositoryLive;

use super::event_adapter::subscribe_organization_event_adapter;

/// Creating an organization inserts the caller's membership, which references their user row.
const SUITE: ServerSuite = ServerSuite::new(&[
    "wallet.wallets",
    "organization.organization_roles",
    "organization.memberships",
    "organization.organizations",
    "platform.roles",
    "user.users",
])
.as_member()
.seeding_callers();

#[tokio::test]
async fn creates_a_wallet_with_balance_0_in_the_same_transaction_as_the_organization() {
    let server = SUITE.start().await;

    let created: CreateOrganizationResponse = server
        .client
        .endpoint("organization", "create")
        .payload(&CreateOrganizationPayload {
            name: "Acme".to_owned(),
        })
        .send()
        .await
        .unwrap();

    let (wallets, empty_wallets) = (
        server
            .database
            .exec(WALLETS_OF, &[&created.id.into_uuid()])
            .await
            .unwrap(),
        server
            .database
            .exec(EMPTY_WALLETS_OF, &[&created.id.into_uuid()])
            .await
            .unwrap(),
    );
    assert_eq!((wallets, empty_wallets), (1, 1));
}

const PROBE_ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0xaaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa_aaaa));
const PROBE_TABLES: &[&str] = &["wallet.wallets", "organization.organizations"];

const WALLETS_OF: &str = "SELECT 1 FROM wallet.wallets WHERE organization_id = $1";
const EMPTY_WALLETS_OF: &str =
    "SELECT 1 FROM wallet.wallets WHERE organization_id = $1 AND balance = 0";

async fn probe_wallets(runtime: &CqrsRuntime) -> u64 {
    runtime
        .database()
        .exec(WALLETS_OF, &[&PROBE_ORGANIZATION.into_uuid()])
        .await
        .unwrap()
}

async fn probe_organizations(runtime: &CqrsRuntime) -> u64 {
    runtime
        .database()
        .exec(
            r#"SELECT 1 FROM "organization".organizations WHERE id = $1"#,
            &[&PROBE_ORGANIZATION.into_uuid()],
        )
        .await
        .unwrap()
}

struct DefectingWalletRepository;

#[async_trait]
impl WalletRepository for DefectingWalletRepository {
    async fn insert_one(&self, _: &WalletRoot) -> Result<(), Failure<InsertWalletError>> {
        Err(Failure::Defect(Defect::msg(
            "simulated wallet command failure",
        )))
    }

    async fn find_one(
        &self,
        _: &Specification<WalletRoot>,
    ) -> Result<Option<WalletRoot>, Failure<PersistenceUnavailable>> {
        Ok(None)
    }
}

/// A publisher-shaped stack: the durable unit of work over the test database, the event bus, and
/// the adapter dispatching to a CreateWallet handler over `wallets`.
async fn publisher_stack(
    wallets: impl FnOnce(&CqrsRuntime) -> Arc<dyn WalletRepository>,
) -> CqrsRuntime {
    let database = integration_database(PROBE_TABLES).await;
    let runtime = CqrsRuntime::new(database, CqrsRuntimeOptions::default());
    let wallets = wallets(&runtime);
    let (event_bus, unit_of_work) = (runtime.event_bus().clone(), runtime.unit_of_work().clone());
    let dispatcher = Dispatcher::<WalletCommandGroup>::new(
        handlers_of(WalletCommandHandlers {
            create_wallet: handler(move |command: CreateWalletCommand| {
                let (wallets, event_bus, unit_of_work) = (
                    Arc::clone(&wallets),
                    event_bus.clone(),
                    unit_of_work.clone(),
                );
                async move {
                    create_wallet_handler(
                        &*wallets,
                        &event_bus,
                        &unit_of_work,
                        &FixedClock::new(),
                        &CryptoFake::new(),
                        command,
                    )
                    .await
                }
            }),
        }),
        DispatcherOptions::new(),
    );
    subscribe_organization_event_adapter(runtime.event_bus(), &dispatcher);
    runtime
}

fn live_wallets(runtime: &CqrsRuntime) -> Arc<dyn WalletRepository> {
    Arc::new(WalletRepositoryLive::new(runtime.database().clone()))
}

/// Inserts the probe organization on the ambient transaction and publishes its creation, then
/// fails if `fail_after` says so.
async fn publish_organization(runtime: &CqrsRuntime, fail_after: bool) -> Result<(), Defect> {
    let (database, event_bus) = (runtime.database().clone(), runtime.event_bus().clone());
    runtime
        .unit_of_work()
        .run(async move {
            database
                .exec(
                    r#"INSERT INTO "organization".organizations (id, name, created_at, updated_at, deleted_at)
                       VALUES ($1, 'Rollback Probe Org', now(), now(), null)"#,
                    &[&PROBE_ORGANIZATION.into_uuid()],
                )
                .await
                .map_err(Defect::new)?;
            event_bus
                .dispatch(vec![AnyEvent::new(OrganizationCreated {
                    organization_id: PROBE_ORGANIZATION,
                    name: "Rollback Probe Org".to_owned(),
                })])
                .await?;
            if fail_after {
                return Err(Defect::msg("publisher failed after the wallet was created"));
            }
            Ok(())
        })
        .await
        .map_err(Defect::new)
}

#[tokio::test]
async fn rolls_back_the_publishers_writes_when_the_dispatched_command_defects() {
    let runtime = publisher_stack(|_| Arc::new(DefectingWalletRepository)).await;

    let published = publish_organization(&runtime, false).await;

    assert!(published.is_err());
    assert_eq!(probe_organizations(&runtime).await, 0);
}

/// The control for the test below: a dispatch that silently did nothing would satisfy it too,
/// since the handler swallows a duplicate.
#[tokio::test]
async fn inserts_the_wallet_when_the_publisher_commits() {
    let runtime = publisher_stack(live_wallets).await;

    publish_organization(&runtime, false).await.unwrap();

    assert_eq!(probe_wallets(&runtime).await, 1);
}

#[tokio::test]
async fn discards_the_dispatched_commands_write_when_the_publisher_rolls_back() {
    let runtime = publisher_stack(live_wallets).await;

    let published = publish_organization(&runtime, true).await;

    assert!(published.is_err());
    assert_eq!(probe_wallets(&runtime).await, 0);
}
