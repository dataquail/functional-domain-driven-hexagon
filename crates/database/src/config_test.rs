use pretty_assertions::assert_eq;

use crate::config::{Config, StatementMode, requires_tls};

const URL: &str = "postgres://user:pass@localhost:5432/app";

#[test]
fn keeps_named_cached_statements_and_a_full_pool_by_default() {
    let settings = Config::new(URL).pool_settings();

    assert_eq!(settings.statement_mode, StatementMode::Cached);
    assert_eq!(settings.max_connections, 10);
}

#[test]
fn stops_preparing_named_statements_behind_a_transaction_mode_pooler() {
    let settings = Config::new(URL)
        .behind_transaction_pooler(true)
        .pool_settings();

    assert_eq!(settings.statement_mode, StatementMode::Unnamed);
}

#[test]
fn holds_at_most_two_connections_behind_a_transaction_mode_pooler() {
    let settings = Config::new(URL)
        .behind_transaction_pooler(true)
        .pool_settings();

    assert_eq!(settings.max_connections, 2);
}

#[test]
fn verifies_the_server_certificate_only_when_ssl_is_on() {
    assert!(
        Config::new(URL)
            .ssl(true)
            .pool_settings()
            .verify_certificates
    );
    assert!(!Config::new(URL).pool_settings().verify_certificates);
}

#[test]
fn reads_tls_from_the_urls_sslmode() {
    assert!(requires_tls("postgres://h/db?sslmode=require"));
    assert!(requires_tls("postgres://h/db?sslmode=verify-full"));
    assert!(!requires_tls("postgres://h/db?sslmode=disable"));
    assert!(!requires_tls(URL));
    assert!(Config::new("postgres://h/db?sslmode=require").ssl);
}

#[test]
fn hands_the_driver_the_url_without_sslmode() {
    let config = Config::new("postgres://h/db?sslmode=verify-full&channel_binding=require");

    assert_eq!(
        config.driver_url(),
        "postgres://h/db?channel_binding=require"
    );
    assert_eq!(
        Config::new("postgres://h/db?sslmode=require").driver_url(),
        "postgres://h/db"
    );
}

#[test]
fn redacts_the_url_when_debug_printed() {
    let printed = format!("{:?}", Config::new(URL));

    assert!(!printed.contains("pass"));
}

#[test]
fn names_the_database_from_the_url_path() {
    assert_eq!(Config::new(URL).database_name().as_deref(), Some("app"));
}
