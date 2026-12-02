use crate::config::Config;
use crate::config::env_vars_test::required_env;
use crate::email::{MailerSelectionError, mailer_live};

fn config(mailer: &str) -> Config {
    let mut env = required_env();
    env.insert("MAILER", mailer.to_owned());
    Config::from_lookup(|name| env.get(name).cloned()).unwrap()
}

#[test]
fn builds_the_log_and_mailpit_transports() {
    assert!(mailer_live(&config("log"), reqwest::Client::new()).is_ok());
    assert!(mailer_live(&config("mailpit"), reqwest::Client::new()).is_ok());
}

#[test]
fn refuses_cloudflare_with_a_message_naming_the_alternatives() {
    let refused = mailer_live(&config("cloudflare"), reqwest::Client::new()).err();
    assert_eq!(refused, Some(MailerSelectionError::CloudflareUnavailable));
    assert!(
        refused
            .unwrap()
            .to_string()
            .contains("\"log\" or \"mailpit\"")
    );
}
