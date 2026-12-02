use std::collections::HashMap;

use pretty_assertions::assert_eq;

use crate::config::{Config, ConfigError, ConfigProblem, MailerKind};

pub(crate) fn required_env() -> HashMap<&'static str, String> {
    [
        ("DATABASE_URL", "postgres://localhost/app"),
        ("IDENTITY_ISSUER", "http://localhost:3002/api/auth/"),
        ("IDENTITY_CLIENT_ID", "client"),
        ("IDENTITY_CLIENT_SECRET", "secret"),
        ("SESSION_COOKIE_SECRET", "0000"),
        ("STRIPE_SECRET_KEY", "sk_test"),
        ("STRIPE_WEBHOOK_SECRET", "whsec_test"),
        ("STRIPE_PRICE_ID_DEFAULT", "price_test"),
    ]
    .into_iter()
    .map(|(name, value)| (name, value.to_owned()))
    .collect()
}

fn read(env: &HashMap<&'static str, String>) -> Result<Config, ConfigError> {
    Config::from_lookup(|name| env.get(name).cloned())
}

#[test]
fn fills_every_optional_variable_with_its_default() {
    let config = read(&required_env()).unwrap();

    assert_eq!(config.app_url, "http://localhost:3000");
    assert_eq!(config.otlp_url, None);
    assert_eq!(
        config.identity_redirect_uri,
        "http://localhost:3000/api/auth/callback"
    );
    assert_eq!(
        config.identity_post_logout_redirect_uri,
        "http://localhost:3000/"
    );
    assert_eq!(config.session_cookie_name, "session");
    assert_eq!(config.session_ttl_seconds, 3600);
    assert_eq!(config.session_absolute_ttl_seconds, 43200);
    assert_eq!(config.session_touch_threshold_seconds, 60);
    assert_eq!(config.api_token_default_ttl_days, 90);
    assert_eq!(config.api_token_touch_threshold_seconds, 60);
    assert_eq!(config.device_code_ttl_seconds, 600);
    assert_eq!(config.device_poll_interval_seconds, 5);
    assert_eq!(config.mailer, MailerKind::Log);
    assert_eq!(config.mail_from_address, "noreply@localhost");
    assert_eq!(config.mail_from_name, "Effect Monorepo");
    assert_eq!(config.mail_daily_cap, 200);
    assert_eq!(config.mailpit_url, "http://localhost:8025");
}

#[test]
fn reads_the_required_variables_and_normalises_the_urls() {
    let mut env = required_env();
    env.insert("APP_URL", "https://app.example.com/some/path".to_owned());
    env.insert("OTLP_URL", "http://localhost:4318/v1/traces".to_owned());
    let config = read(&env).unwrap();

    assert_eq!(config.app_url, "https://app.example.com");
    assert_eq!(config.identity_issuer, "http://localhost:3002/api/auth");
    assert_eq!(config.identity_client_id, "client");
    assert_eq!(config.session_cookie_secret.expose(), "0000");
    assert_eq!(
        config.otlp_url.map(String::from),
        Some("http://localhost:4318/v1/traces".to_owned())
    );
    assert_eq!(config.stripe_price_id_default, "price_test");
}

#[test]
fn reports_every_missing_required_variable_at_once() {
    let error = read(&HashMap::new()).unwrap_err();
    let missing: Vec<&str> = error
        .problems
        .iter()
        .filter_map(|problem| match problem {
            ConfigProblem::Missing { name } => Some(*name),
            ConfigProblem::Invalid { .. } => None,
        })
        .collect();
    assert_eq!(
        missing,
        [
            "DATABASE_URL",
            "IDENTITY_ISSUER",
            "IDENTITY_CLIENT_ID",
            "IDENTITY_CLIENT_SECRET",
            "SESSION_COOKIE_SECRET",
            "STRIPE_SECRET_KEY",
            "STRIPE_WEBHOOK_SECRET",
            "STRIPE_PRICE_ID_DEFAULT",
        ]
    );
}

#[test]
fn refuses_a_value_that_does_not_parse_rather_than_defaulting_it() {
    let mut env = required_env();
    env.insert("SESSION_TTL_SECONDS", "1.5".to_owned());
    env.insert("MAILER", "smtp".to_owned());
    env.insert("OTLP_URL", "not a url".to_owned());
    let names: Vec<&str> = read(&env)
        .unwrap_err()
        .problems
        .iter()
        .map(|problem| match problem {
            ConfigProblem::Missing { name } | ConfigProblem::Invalid { name, .. } => *name,
        })
        .collect();
    assert_eq!(names, ["OTLP_URL", "SESSION_TTL_SECONDS", "MAILER"]);
}

#[test]
fn never_prints_a_secret() {
    let config = read(&required_env()).unwrap();
    assert!(!format!("{config:?}").contains("whsec_test"));
}

#[test]
fn the_test_configuration_is_the_defaults_over_placeholder_secrets() {
    let read = read(&required_env()).unwrap();
    let for_tests = Config::for_tests();

    assert_eq!(for_tests.app_url, read.app_url);
    assert_eq!(for_tests.identity_redirect_uri, read.identity_redirect_uri);
    assert_eq!(
        for_tests.identity_post_logout_redirect_uri,
        read.identity_post_logout_redirect_uri
    );
    assert_eq!(for_tests.session_ttl_seconds, read.session_ttl_seconds);
    assert_eq!(for_tests.mailer, MailerKind::Log);
    assert_eq!(for_tests.mail_from_address, read.mail_from_address);
}
