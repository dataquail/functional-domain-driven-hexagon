use std::sync::Arc;

use async_trait::async_trait;
use database::Database;

use crate::config::Config;
use crate::config::env_vars_test::required_env;
use crate::email::{MailerReach, MailerSelectionError, mailer_live};
use crate::runtime::{EmailBinding, EmailBindingMessage, EmailBindingRefused, ReqwestHttpClient};

struct AcceptingBinding;

#[async_trait]
impl EmailBinding for AcceptingBinding {
    async fn send(&self, _message: EmailBindingMessage) -> Result<(), EmailBindingRefused> {
        Ok(())
    }
}

fn config(mailer: &str) -> Config {
    let mut env = required_env();
    env.insert("MAILER", mailer.to_owned());
    Config::from_lookup(|name| env.get(name).cloned()).unwrap()
}

fn reach(email_binding: Option<Arc<dyn EmailBinding>>) -> MailerReach {
    MailerReach {
        http: Arc::new(ReqwestHttpClient::new().unwrap()),
        email_binding,
        database: Database::connect(&database::Config::new("postgres://localhost/unused_test"))
            .unwrap(),
    }
}

#[test]
fn builds_the_log_and_mailpit_transports() {
    assert!(mailer_live(&config("log"), reach(None)).is_ok());
    assert!(mailer_live(&config("mailpit"), reach(None)).is_ok());
}

#[test]
fn builds_the_capped_cloudflare_transport_over_the_email_binding() {
    assert!(
        mailer_live(
            &config("cloudflare"),
            reach(Some(Arc::new(AcceptingBinding)))
        )
        .is_ok()
    );
}

#[test]
fn refuses_cloudflare_without_the_binding_with_a_message_naming_the_alternatives() {
    let refused = mailer_live(&config("cloudflare"), reach(None)).err();
    assert_eq!(refused, Some(MailerSelectionError::CloudflareUnavailable));
    assert!(
        refused
            .unwrap()
            .to_string()
            .contains("\"log\" or \"mailpit\"")
    );
}
