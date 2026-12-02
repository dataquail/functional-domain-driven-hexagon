use std::sync::Arc;

use auth_application::commands::approve_device_grant::command::ApproveDeviceGrantCommand;
use auth_application::commands::approve_device_grant::handler::approve_device_grant_handler;
use auth_application::commands::mint_api_token::command::MintApiTokenCommand;
use auth_application::commands::mint_api_token::handler::mint_api_token_handler;
use auth_application::commands::poll_device_grant::command::PollDeviceGrantCommand;
use auth_application::commands::poll_device_grant::handler::{
    PollDeviceGrantDependencies, poll_device_grant_handler,
};
use auth_application::commands::revoke_api_token::command::RevokeApiTokenCommand;
use auth_application::commands::revoke_api_token::handler::revoke_api_token_handler;
use auth_application::commands::revoke_session::command::RevokeSessionCommand;
use auth_application::commands::revoke_session::handler::revoke_session_handler;
use auth_application::commands::sign_in::command::SignInCommand;
use auth_application::commands::sign_in::handler::{SignInDependencies, sign_in_handler};
use auth_application::commands::start_device_grant::command::StartDeviceGrantCommand;
use auth_application::commands::start_device_grant::handler::start_device_grant_handler;
use auth_application::commands::touch_api_token::command::TouchApiTokenCommand;
use auth_application::commands::touch_api_token::handler::touch_api_token_handler;
use auth_application::commands::touch_session::command::TouchSessionCommand;
use auth_application::commands::touch_session::handler::touch_session_handler;
use auth_application::commands::{AuthCommandGroup, AuthCommandHandlers};
use auth_domain::ports::acl::user_provisioning_acl::UserProvisioning;
use auth_domain::ports::repositories::api_token_repository::ApiTokenRepository;
use auth_domain::ports::repositories::auth_identity_repository::AuthIdentityRepository;
use auth_domain::ports::repositories::device_grant_repository::DeviceGrantRepository;
use auth_domain::ports::repositories::session_repository::SessionRepository;
use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use kernel::ports::{Clock, Crypto};
use unit_of_work::UnitOfWork;

/// The issuer's subject is user-correlatable and the user and device codes are bearer
/// credentials, so none reaches a span; each handler annotates the ids it resolves.
fn span_attributes() -> SpanAttributes<AuthCommandGroup> {
    SpanAttributes::new()
        .with(|command: &TouchSessionCommand| {
            vec![("auth.session.id", command.session_id.to_string().into())]
        })
        .with(|command: &RevokeSessionCommand| {
            vec![("auth.session.id", command.session_id.to_string().into())]
        })
        .with(|command: &MintApiTokenCommand| vec![("user.id", command.user_id.to_string().into())])
        .with(|command: &RevokeApiTokenCommand| {
            vec![
                ("auth.api_token.id", command.api_token_id.to_string().into()),
                ("user.id", command.user_id.to_string().into()),
            ]
        })
        .with(|command: &TouchApiTokenCommand| {
            vec![("auth.api_token.id", command.api_token_id.to_string().into())]
        })
        .with(|command: &ApproveDeviceGrantCommand| {
            vec![("user.id", command.user_id.to_string().into())]
        })
}

pub struct AuthCommandDependencies {
    pub identities: Arc<dyn AuthIdentityRepository>,
    pub sessions: Arc<dyn SessionRepository>,
    pub tokens: Arc<dyn ApiTokenRepository>,
    pub grants: Arc<dyn DeviceGrantRepository>,
    pub provisioning: Arc<dyn UserProvisioning>,
    pub unit_of_work: UnitOfWork,
    pub clock: Arc<dyn Clock>,
    pub crypto: Arc<dyn Crypto>,
}

/// This module's slice of the write-side dispatch surface.
pub fn auth_commands(dependencies: AuthCommandDependencies) -> Dispatcher<AuthCommandGroup> {
    let deps = Arc::new(dependencies);
    let shared = move || Arc::clone(&deps);
    let (sign_in, touch_session, revoke_session) = (shared(), shared(), shared());
    let (mint, revoke_token, touch_token) = (shared(), shared(), shared());
    let (start, approve, poll) = (shared(), shared(), shared());
    Dispatcher::new(
        handlers_of(AuthCommandHandlers {
            sign_in: handler(move |command: SignInCommand| {
                let deps = Arc::clone(&sign_in);
                async move {
                    sign_in_handler(
                        SignInDependencies {
                            identities: &*deps.identities,
                            sessions: &*deps.sessions,
                            provisioning: &*deps.provisioning,
                            unit_of_work: &deps.unit_of_work,
                            clock: &*deps.clock,
                            crypto: &*deps.crypto,
                        },
                        command,
                    )
                    .await
                }
            }),
            touch_session: handler(move |command: TouchSessionCommand| {
                let deps = Arc::clone(&touch_session);
                async move { touch_session_handler(&*deps.sessions, &*deps.clock, command).await }
            }),
            revoke_session: handler(move |command: RevokeSessionCommand| {
                let deps = Arc::clone(&revoke_session);
                async move { revoke_session_handler(&*deps.sessions, command).await }
            }),
            mint_api_token: handler(move |command: MintApiTokenCommand| {
                let deps = Arc::clone(&mint);
                async move {
                    mint_api_token_handler(
                        &*deps.tokens,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            revoke_api_token: handler(move |command: RevokeApiTokenCommand| {
                let deps = Arc::clone(&revoke_token);
                async move { revoke_api_token_handler(&*deps.tokens, &deps.unit_of_work, command).await }
            }),
            touch_api_token: handler(move |command: TouchApiTokenCommand| {
                let deps = Arc::clone(&touch_token);
                async move { touch_api_token_handler(&*deps.tokens, &*deps.clock, command).await }
            }),
            start_device_grant: handler(move |command: StartDeviceGrantCommand| {
                let deps = Arc::clone(&start);
                async move {
                    start_device_grant_handler(
                        &*deps.grants,
                        &deps.unit_of_work,
                        &*deps.clock,
                        &*deps.crypto,
                        command,
                    )
                    .await
                }
            }),
            approve_device_grant: handler(move |command: ApproveDeviceGrantCommand| {
                let deps = Arc::clone(&approve);
                async move {
                    approve_device_grant_handler(
                        &*deps.grants,
                        &deps.unit_of_work,
                        &*deps.clock,
                        command,
                    )
                    .await
                }
            }),
            poll_device_grant: handler(move |command: PollDeviceGrantCommand| {
                let deps = Arc::clone(&poll);
                async move {
                    poll_device_grant_handler(
                        PollDeviceGrantDependencies {
                            grants: &*deps.grants,
                            tokens: &*deps.tokens,
                            unit_of_work: &deps.unit_of_work,
                            clock: &*deps.clock,
                            crypto: &*deps.crypto,
                        },
                        command,
                    )
                    .await
                }
            }),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
