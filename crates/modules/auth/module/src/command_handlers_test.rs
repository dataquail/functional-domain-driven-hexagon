use auth_application::commands::AuthCommandGroup;
use auth_application::commands::approve_device_grant::command::ApproveDeviceGrantCommand;
use auth_application::commands::mint_api_token::command::MintApiTokenCommand;
use auth_application::commands::poll_device_grant::command::PollDeviceGrantCommand;
use auth_application::commands::revoke_api_token::command::RevokeApiTokenCommand;
use auth_application::commands::revoke_session::command::RevokeSessionCommand;
use auth_application::commands::sign_in::command::SignInCommand;
use auth_application::commands::start_device_grant::command::StartDeviceGrantCommand;
use auth_application::commands::touch_api_token::command::TouchApiTokenCommand;
use auth_application::commands::touch_session::command::TouchSessionCommand;
use cqrs::testing::check_serializable;
use pretty_assertions::assert_eq;

#[test]
fn every_auth_command_can_travel_as_json() {
    let problems = check_serializable::<AuthCommandGroup>()
        .message::<SignInCommand>()
        .message::<TouchSessionCommand>()
        .message::<RevokeSessionCommand>()
        .message::<MintApiTokenCommand>()
        .message::<RevokeApiTokenCommand>()
        .message::<TouchApiTokenCommand>()
        .message::<StartDeviceGrantCommand>()
        .message::<ApproveDeviceGrantCommand>()
        .message::<PollDeviceGrantCommand>()
        .finish();

    assert_eq!(problems, vec![]);
}
