use std::fmt;

use url::Url;

use crate::config::redacted::Redacted;

/// Which transport `MAILER` selects.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MailerKind {
    Log,
    Mailpit,
    Cloudflare,
}

/// One variable that is missing or does not parse.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConfigProblem {
    Missing { name: &'static str },
    Invalid { name: &'static str, reason: String },
}

impl fmt::Display for ConfigProblem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Missing { name } => write!(f, "{name} is required but not set"),
            Self::Invalid { name, reason } => write!(f, "{name} is invalid: {reason}"),
        }
    }
}

/// Every problem found, so one boot reports them all.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("invalid configuration: {}", .problems.iter().map(ToString::to_string).collect::<Vec<_>>().join("; "))]
pub struct ConfigError {
    pub problems: Vec<ConfigProblem>,
}

/// The variables of `env-vars.ts`, with its names and defaults.
#[derive(Debug, Clone)]
pub struct Config {
    /// The origin of `APP_URL`.
    pub app_url: String,
    pub database_url: Redacted,
    pub otlp_url: Option<Url>,
    /// `IDENTITY_ISSUER` with no trailing slash.
    pub identity_issuer: String,
    pub identity_client_id: String,
    pub identity_client_secret: Redacted,
    pub identity_redirect_uri: String,
    pub identity_post_logout_redirect_uri: String,
    pub session_cookie_name: String,
    pub session_cookie_secret: Redacted,
    pub session_ttl_seconds: i64,
    pub session_absolute_ttl_seconds: i64,
    pub session_touch_threshold_seconds: i64,
    pub api_token_default_ttl_days: i64,
    pub api_token_touch_threshold_seconds: i64,
    pub device_code_ttl_seconds: i64,
    pub device_poll_interval_seconds: i64,
    pub mailer: MailerKind,
    pub mail_from_address: String,
    pub mail_from_name: String,
    pub mail_daily_cap: i64,
    pub mailpit_url: String,
    pub stripe_secret_key: Redacted,
    pub stripe_webhook_secret: Redacted,
    pub stripe_price_id_default: String,
}

struct Reader<F> {
    lookup: F,
    problems: Vec<ConfigProblem>,
}

impl<F: Fn(&str) -> Option<String>> Reader<F> {
    fn optional<T>(
        &mut self,
        name: &'static str,
        parse: impl FnOnce(&str) -> Result<T, String>,
    ) -> Option<T> {
        let raw = (self.lookup)(name)?;
        match parse(&raw) {
            Ok(value) => Some(value),
            Err(reason) => {
                self.problems.push(ConfigProblem::Invalid { name, reason });
                None
            }
        }
    }

    fn required<T: Default>(
        &mut self,
        name: &'static str,
        parse: impl FnOnce(&str) -> Result<T, String>,
    ) -> T {
        if (self.lookup)(name).is_none() {
            self.problems.push(ConfigProblem::Missing { name });
            return T::default();
        }
        self.optional(name, parse).unwrap_or_default()
    }

    fn with_default<T>(
        &mut self,
        name: &'static str,
        default: T,
        parse: impl FnOnce(&str) -> Result<T, String>,
    ) -> T {
        if (self.lookup)(name).is_none() {
            return default;
        }
        self.optional(name, parse).unwrap_or(default)
    }

    fn string(&mut self, name: &'static str) -> String {
        self.required(name, text)
    }

    fn string_or(&mut self, name: &'static str, default: &str) -> String {
        self.with_default(name, default.to_owned(), text)
    }

    fn secret(&mut self, name: &'static str) -> Redacted {
        Redacted::new(self.string(name))
    }

    fn int_or(&mut self, name: &'static str, default: i64) -> i64 {
        self.with_default(name, default, integer)
    }
}

fn text(raw: &str) -> Result<String, String> {
    Ok(raw.to_owned())
}

fn integer(raw: &str) -> Result<i64, String> {
    raw.trim()
        .parse::<i64>()
        .map_err(|_| format!("expected an integer, got {raw:?}"))
}

fn url(raw: &str) -> Result<Url, String> {
    Url::parse(raw).map_err(|error| format!("expected a URL, got {raw:?}: {error}"))
}

fn mailer(raw: &str) -> Result<MailerKind, String> {
    match raw {
        "log" => Ok(MailerKind::Log),
        "mailpit" => Ok(MailerKind::Mailpit),
        "cloudflare" => Ok(MailerKind::Cloudflare),
        other => Err(format!(
            "expected one of \"log\", \"mailpit\", \"cloudflare\", got {other:?}"
        )),
    }
}

impl Config {
    /// What a test composition root assembles with: every default, a log mailer and inert
    /// stand-ins for the required secrets, none of which reaches a real issuer or provider.
    pub fn for_tests() -> Self {
        Self {
            app_url: "http://localhost:3000".to_owned(),
            database_url: Redacted::new("postgres://localhost/test"),
            otlp_url: None,
            identity_issuer: "http://localhost:3002/api/auth".to_owned(),
            identity_client_id: "test-client".to_owned(),
            identity_client_secret: Redacted::new("test-secret"),
            identity_redirect_uri: "http://localhost:3000/api/auth/callback".to_owned(),
            identity_post_logout_redirect_uri: "http://localhost:3000/".to_owned(),
            session_cookie_name: "session".to_owned(),
            session_cookie_secret: Redacted::new("0000"),
            session_ttl_seconds: 3600,
            session_absolute_ttl_seconds: 43200,
            session_touch_threshold_seconds: 60,
            api_token_default_ttl_days: 90,
            api_token_touch_threshold_seconds: 60,
            device_code_ttl_seconds: 600,
            device_poll_interval_seconds: 5,
            mailer: MailerKind::Log,
            mail_from_address: "noreply@localhost".to_owned(),
            mail_from_name: "Effect Monorepo".to_owned(),
            mail_daily_cap: 200,
            mailpit_url: "http://localhost:8025".to_owned(),
            stripe_secret_key: Redacted::new("sk_test"),
            stripe_webhook_secret: Redacted::new("whsec_test"),
            stripe_price_id_default: "price_test".to_owned(),
        }
    }

    /// Reads the process environment.
    pub fn from_env() -> Result<Self, ConfigError> {
        Self::from_lookup(|name| std::env::var(name).ok())
    }

    /// Reads through `lookup` (a test passes a map).
    pub fn from_lookup(lookup: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let mut env = Reader {
            lookup,
            problems: Vec::new(),
        };
        let config = Self {
            app_url: env.with_default("APP_URL", "http://localhost:3000".to_owned(), |raw| {
                url(raw).map(|parsed| parsed.origin().ascii_serialization())
            }),
            database_url: env.secret("DATABASE_URL"),
            otlp_url: env.optional("OTLP_URL", url),
            identity_issuer: env.required("IDENTITY_ISSUER", |raw| {
                url(raw).map(|parsed| parsed.as_str().trim_end_matches('/').to_owned())
            }),
            identity_client_id: env.string("IDENTITY_CLIENT_ID"),
            identity_client_secret: env.secret("IDENTITY_CLIENT_SECRET"),
            identity_redirect_uri: env.string_or(
                "IDENTITY_REDIRECT_URI",
                "http://localhost:3000/api/auth/callback",
            ),
            identity_post_logout_redirect_uri: env.string_or(
                "IDENTITY_POST_LOGOUT_REDIRECT_URI",
                "http://localhost:3000/",
            ),
            session_cookie_name: env.string_or("SESSION_COOKIE_NAME", "session"),
            session_cookie_secret: env.secret("SESSION_COOKIE_SECRET"),
            session_ttl_seconds: env.int_or("SESSION_TTL_SECONDS", 3600),
            session_absolute_ttl_seconds: env.int_or("SESSION_ABSOLUTE_TTL_SECONDS", 43200),
            session_touch_threshold_seconds: env.int_or("SESSION_TOUCH_THRESHOLD_SECONDS", 60),
            api_token_default_ttl_days: env.int_or("API_TOKEN_DEFAULT_TTL_DAYS", 90),
            api_token_touch_threshold_seconds: env.int_or("API_TOKEN_TOUCH_THRESHOLD_SECONDS", 60),
            device_code_ttl_seconds: env.int_or("DEVICE_CODE_TTL_SECONDS", 600),
            device_poll_interval_seconds: env.int_or("DEVICE_POLL_INTERVAL_SECONDS", 5),
            mailer: env.with_default("MAILER", MailerKind::Log, mailer),
            mail_from_address: env.string_or("MAIL_FROM_ADDRESS", "noreply@localhost"),
            mail_from_name: env.string_or("MAIL_FROM_NAME", "Effect Monorepo"),
            mail_daily_cap: env.int_or("MAIL_DAILY_CAP", 200),
            mailpit_url: env.string_or("MAILPIT_URL", "http://localhost:8025"),
            stripe_secret_key: env.secret("STRIPE_SECRET_KEY"),
            stripe_webhook_secret: env.secret("STRIPE_WEBHOOK_SECRET"),
            stripe_price_id_default: env.string("STRIPE_PRICE_ID_DEFAULT"),
        };
        if env.problems.is_empty() {
            Ok(config)
        } else {
            Err(ConfigError {
                problems: env.problems,
            })
        }
    }
}

impl Default for Redacted {
    fn default() -> Self {
        Self::new("")
    }
}
