use std::sync::Arc;

use cqrs::{Dispatcher, DispatcherOptions, EventBus, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use unit_of_work::UnitOfWork;
use wallet_application::commands::create_wallet::command::CreateWalletCommand;
use wallet_application::commands::create_wallet::handler::create_wallet_handler;
use wallet_application::commands::{WalletCommandGroup, WalletCommandHandlers};
use wallet_domain::ports::repositories::wallet_repository::WalletRepository;

fn span_attributes() -> SpanAttributes<WalletCommandGroup> {
    SpanAttributes::new().with(|command: &CreateWalletCommand| {
        vec![(
            "organization.id",
            command.organization_id.to_string().into(),
        )]
    })
}

pub struct WalletCommandDependencies {
    pub wallets: Arc<dyn WalletRepository>,
    pub event_bus: EventBus,
    pub unit_of_work: UnitOfWork,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

/// This module's slice of the write-side dispatch surface.
pub fn wallet_commands(dependencies: WalletCommandDependencies) -> Dispatcher<WalletCommandGroup> {
    let dependencies = Arc::new(dependencies);
    Dispatcher::new(
        handlers_of(WalletCommandHandlers {
            create_wallet: handler(move |command: CreateWalletCommand| {
                let deps = Arc::clone(&dependencies);
                async move {
                    create_wallet_handler(
                        &*deps.wallets,
                        &deps.event_bus,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
