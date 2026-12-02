use std::sync::{Arc, Mutex, PoisonError};

use cqrs::{AnyEvent, Dispatcher, DispatcherOptions, handler, handlers_of};
use kernel::ddd::OrganizationId;
use pretty_assertions::assert_eq;
use unit_of_work::testing::PassThroughUnitOfWork;
use uuid::Uuid;
use wallet_application::commands::create_wallet::command::CreateWalletCommand;
use wallet_imports::organization_access_domain_events::OrganizationCreated;

use super::event_adapter::subscribe_organization_event_adapter;

const ORGANIZATION: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

cqrs::command_group! {
    struct RecordedCommands;
    struct RecordedHandlers {
        create_wallet: CreateWalletCommand,
    }
}

#[tokio::test]
async fn translates_organization_created_into_a_create_wallet_command_dispatch() {
    let unit_of_work = PassThroughUnitOfWork::new();
    let event_bus = unit_of_work.event_bus();
    let sent: Arc<Mutex<Vec<CreateWalletCommand>>> = Arc::default();
    let recorded = Arc::clone(&sent);
    let dispatcher = Dispatcher::<RecordedCommands>::new(
        handlers_of(RecordedHandlers {
            create_wallet: handler(move |command: CreateWalletCommand| {
                recorded
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .push(command);
                async { Ok(()) }
            }),
        }),
        DispatcherOptions::new(),
    );
    subscribe_organization_event_adapter(&event_bus, &dispatcher);

    let publisher_bus = event_bus.clone();
    unit_of_work
        .run(async move {
            publisher_bus
                .dispatch(vec![AnyEvent::new(OrganizationCreated {
                    organization_id: ORGANIZATION,
                    name: "Acme".to_owned(),
                })])
                .await
        })
        .await
        .unwrap();

    assert_eq!(
        sent.lock().unwrap_or_else(PoisonError::into_inner).clone(),
        vec![CreateWalletCommand {
            organization_id: ORGANIZATION
        }]
    );
}
