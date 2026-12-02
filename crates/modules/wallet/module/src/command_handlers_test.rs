use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;
use wallet_application::commands::WalletCommandGroup;
use wallet_application::commands::create_wallet::command::CreateWalletCommand;

#[test]
fn every_wallet_command_can_travel_as_json() {
    let problems = check_serializable::<WalletCommandGroup>()
        .message::<CreateWalletCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
