pub mod create_wallet;

cqrs::command_group! {
    pub struct WalletCommandGroup;
    pub struct WalletCommandHandlers {
        create_wallet: create_wallet::command::CreateWalletCommand,
    }
}
