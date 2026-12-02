use cqrs::{Dispatcher, EventBus, EventResult, Failure, Group, InGroup};
use wallet_application::commands::create_wallet::command::CreateWalletCommand;
use wallet_imports::organization_access_domain_events::OrganizationCreated;

/// In the publisher's transaction: the wallet commits with its organization, and a wallet that
/// cannot be created rolls the organization back.
pub fn subscribe_organization_event_adapter<G: Group>(
    event_bus: &EventBus,
    commands: &Dispatcher<G>,
) where
    CreateWalletCommand: InGroup<G>,
{
    let commands = commands.clone();
    event_bus.subscribe(move |event: OrganizationCreated| create_wallet(commands.clone(), event));
}

/// A store that is down becomes a defect too, so the publisher answers 500 rather than 503.
async fn create_wallet<G: Group>(commands: Dispatcher<G>, event: OrganizationCreated) -> EventResult
where
    CreateWalletCommand: InGroup<G>,
{
    commands
        .execute(CreateWalletCommand {
            organization_id: event.organization_id,
        })
        .await
        .map_err(Failure::or_die)
}
