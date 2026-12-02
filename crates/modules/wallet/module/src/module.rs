use std::sync::Arc;

use cqrs::Dispatcher;
use kernel::ports::{Clock, Crypto};
use platform_infra::cqrs_runtime::CqrsRuntime;
use wallet_application::commands::WalletCommandGroup;
use wallet_infrastructure::repositories::wallet::repository_live::WalletRepositoryLive;
use wallet_interface::events::organization::event_adapter::subscribe_organization_event_adapter;

use crate::command_handlers::{WalletCommandDependencies, wallet_commands};

/// The wallet module's dispatch surface. It has no HTTP routes and no peer surface: its only
/// inbound adapter reacts to `OrganizationCreated` on the runtime's event bus.
pub struct WalletModule {
    pub commands: Dispatcher<WalletCommandGroup>,
}

impl WalletModule {
    /// The adapter dispatches through this module's own dispatcher, because the app's bus is built
    /// after the modules.
    pub fn new(runtime: &CqrsRuntime, clock: Arc<dyn Clock>, crypto: Arc<dyn Crypto>) -> Self {
        let commands = wallet_commands(WalletCommandDependencies {
            wallets: Arc::new(WalletRepositoryLive::new(runtime.database().clone())),
            event_bus: runtime.event_bus().clone(),
            unit_of_work: runtime.unit_of_work().clone(),
            clock,
            crypto,
        });
        subscribe_organization_event_adapter(runtime.event_bus(), &commands);
        Self { commands }
    }
}
