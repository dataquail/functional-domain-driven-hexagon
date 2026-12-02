use std::rc::Rc;
use std::sync::Arc;

use auth_module::platform::{
    AuthCommandGroup, AuthModule, AuthQueryGroup, AuthReaches, AuthSettings,
    auth_event_span_attributes, auth_routes,
};
use cqrs::{BusOptions, Read, Write};
use platform_infra::config::Config;

use super::role::role;
use super::user::user;
use super::{ModuleEntry, ModuleParts, Modules};
use crate::application::AssemblyError;

fn settings(config: &Config) -> AuthSettings {
    AuthSettings {
        app_url: config.app_url.clone(),
        identity_issuer: config.identity_issuer.clone(),
        identity_client_id: config.identity_client_id.clone(),
        identity_client_secret: config.identity_client_secret.clone(),
        identity_redirect_uri: config.identity_redirect_uri.clone(),
        identity_post_logout_redirect_uri: config.identity_post_logout_redirect_uri.clone(),
        session_cookie_name: config.session_cookie_name.clone(),
        session_cookie_secret: config.session_cookie_secret.clone(),
        session_ttl_seconds: config.session_ttl_seconds,
        session_absolute_ttl_seconds: config.session_absolute_ttl_seconds,
        api_token_default_ttl_days: config.api_token_default_ttl_days,
        device_code_ttl_seconds: config.device_code_ttl_seconds,
        device_poll_interval_seconds: config.device_poll_interval_seconds,
    }
}

pub(crate) fn auth(modules: &Modules<'_>) -> Rc<AuthModule> {
    modules.get_or_build(|modules| {
        AuthModule::new(
            modules.runtime,
            Arc::clone(&modules.clock),
            Arc::clone(&modules.crypto),
            AuthReaches {
                role: &role(modules),
                user: &user(modules),
                issuer_transport: Arc::clone(&modules.adapters.issuer_transport),
            },
            settings(modules.config),
        )
    })
}

fn declare_commands(options: BusOptions<Write>) -> BusOptions<Write> {
    options.declared_in::<AuthCommandGroup>()
}

fn declare_queries(options: BusOptions<Read>) -> BusOptions<Read> {
    options.declared_in::<AuthQueryGroup>()
}

fn assemble(modules: &Modules<'_>) -> Result<ModuleParts, AssemblyError> {
    let auth = auth(modules);
    let http_deps = auth.http_deps.clone();
    Ok(ModuleParts {
        command_tables: vec![auth.commands.table()],
        query_tables: vec![auth.queries.table()],
        declare_commands: Some(declare_commands),
        declare_queries: Some(declare_queries),
        http: Some(Box::new(move |router| auth_routes(router, http_deps))),
        ..ModuleParts::default()
    })
}

pub(crate) const ENTRY: ModuleEntry = ModuleEntry {
    event_span_attributes: auth_event_span_attributes,
    assemble,
};
