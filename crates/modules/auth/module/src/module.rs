use std::sync::Arc;

use auth_application::commands::AuthCommandGroup;
use auth_application::queries::AuthQueryGroup;
use auth_infrastructure::acl::platform_roles::acl_live::PlatformRolesLive;
use auth_infrastructure::acl::user_provisioning::acl_live::UserProvisioningLive;
use auth_infrastructure::clients::oidc::client_live::{OidcClientLive, OidcSettings};
use auth_infrastructure::repositories::api_token::repository_live::ApiTokenRepositoryLive;
use auth_infrastructure::repositories::auth_identity::repository_live::AuthIdentityRepositoryLive;
use auth_infrastructure::repositories::device_grant::repository_live::DeviceGrantRepositoryLive;
use auth_infrastructure::repositories::session::repository_live::SessionRepositoryLive;
use auth_interface::http::endpoint_groups::AuthHttpDeps;
use cqrs::Dispatcher;
use kernel::ports::{Clock, Crypto};
use platform_infra::auth::CookieCodec;
use platform_infra::config::Redacted;
use platform_infra::cqrs_runtime::CqrsRuntime;
use platform_infra::runtime::IssuerTransport;
use role_module::module::RoleModule;
use user_module::module::UserModule;

use crate::command_handlers::{AuthCommandDependencies, auth_commands};
use crate::query_handlers::auth_queries;

/// The configured values the auth module runs with, as plain values.
#[derive(Clone)]
pub struct AuthSettings {
    pub app_url: String,
    pub identity_issuer: String,
    pub identity_client_id: String,
    pub identity_client_secret: Redacted,
    pub identity_redirect_uri: String,
    pub identity_post_logout_redirect_uri: String,
    pub session_cookie_name: String,
    pub session_cookie_secret: Redacted,
    pub session_ttl_seconds: i64,
    pub session_absolute_ttl_seconds: i64,
    pub api_token_default_ttl_days: i64,
    pub device_code_ttl_seconds: i64,
    pub device_poll_interval_seconds: i64,
}

/// What the auth module reaches outside itself.
pub struct AuthReaches<'a> {
    pub role: &'a RoleModule,
    pub user: &'a UserModule,
    pub issuer_transport: Arc<dyn IssuerTransport>,
}

/// The auth module's dispatch surfaces, and the http deps its endpoints resolve per request.
/// Its routes are `auth_routes` in `platform`.
pub struct AuthModule {
    pub commands: Dispatcher<AuthCommandGroup>,
    pub queries: Dispatcher<AuthQueryGroup>,
    pub http_deps: AuthHttpDeps,
}

impl AuthModule {
    pub fn new(
        runtime: &CqrsRuntime,
        clock: Arc<dyn Clock>,
        crypto: Arc<dyn Crypto>,
        reaches: AuthReaches<'_>,
        settings: AuthSettings,
    ) -> Self {
        let database = runtime.database();
        let oidc = OidcClientLive::new(
            OidcSettings {
                issuer: settings.identity_issuer,
                client_id: settings.identity_client_id,
                client_secret: settings.identity_client_secret.expose().to_owned(),
                redirect_uri: settings.identity_redirect_uri.clone(),
                post_logout_redirect_uri: settings.identity_post_logout_redirect_uri,
            },
            reaches.issuer_transport,
            Arc::clone(&clock),
            Arc::clone(&crypto),
        );
        Self {
            commands: auth_commands(AuthCommandDependencies {
                identities: Arc::new(AuthIdentityRepositoryLive::new(database.clone())),
                sessions: Arc::new(SessionRepositoryLive::new(database.clone())),
                tokens: Arc::new(ApiTokenRepositoryLive::new(database.clone())),
                grants: Arc::new(DeviceGrantRepositoryLive::new(database.clone())),
                provisioning: Arc::new(UserProvisioningLive::new(
                    reaches.user.commands.subset(),
                    reaches.user.queries.subset(),
                )),
                unit_of_work: runtime.unit_of_work().clone(),
                clock: Arc::clone(&clock),
                crypto,
            }),
            queries: auth_queries(
                database,
                clock,
                Arc::new(PlatformRolesLive::new(reaches.role.queries.subset())),
            ),
            http_deps: AuthHttpDeps {
                oidc: Arc::new(oidc),
                codec: CookieCodec::new(settings.session_cookie_secret),
                app_url: settings.app_url,
                identity_redirect_uri: settings.identity_redirect_uri,
                session_cookie_name: settings.session_cookie_name,
                session_ttl_seconds: settings.session_ttl_seconds,
                session_absolute_ttl_seconds: settings.session_absolute_ttl_seconds,
                api_token_default_ttl_days: settings.api_token_default_ttl_days,
                device_code_ttl_seconds: settings.device_code_ttl_seconds,
                device_poll_interval_seconds: settings.device_poll_interval_seconds,
            },
        }
    }
}
