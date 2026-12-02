pub mod approve_device_grant;
pub mod mint_api_token;
pub mod poll_device_grant;
pub mod revoke_api_token;
pub mod revoke_session;
pub mod sign_in;
pub mod start_device_grant;
pub mod touch_api_token;
pub mod touch_session;

cqrs::command_group! {
    pub struct AuthCommandGroup;
    pub struct AuthCommandHandlers {
        sign_in: sign_in::command::SignInCommand,
        touch_session: touch_session::command::TouchSessionCommand,
        revoke_session: revoke_session::command::RevokeSessionCommand,
        mint_api_token: mint_api_token::command::MintApiTokenCommand,
        revoke_api_token: revoke_api_token::command::RevokeApiTokenCommand,
        touch_api_token: touch_api_token::command::TouchApiTokenCommand,
        start_device_grant: start_device_grant::command::StartDeviceGrantCommand,
        approve_device_grant: approve_device_grant::command::ApproveDeviceGrantCommand,
        poll_device_grant: poll_device_grant::command::PollDeviceGrantCommand,
    }
}
