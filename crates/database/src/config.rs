use std::fmt;
use std::time::Duration;

use url::Url;

const TLS_MODES: [&str; 3] = ["require", "verify-ca", "verify-full"];

const DEFAULT_MAX_CONNECTIONS: usize = 10;

// Hyperdrive pools in transaction mode, so it owns reuse; the client keeps only what one invocation needs.
const TRANSACTION_POOLER_MAX_CONNECTIONS: usize = 2;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(30);

const CHECKOUT_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Clone)]
pub struct Config {
    pub url: String,
    pub ssl: bool,
    pub behind_transaction_pooler: bool,
}

impl Config {
    pub fn new(url: impl Into<String>) -> Self {
        let url = url.into();
        let ssl = requires_tls(&url);

        Self {
            url,
            ssl,
            behind_transaction_pooler: false,
        }
    }

    pub fn behind_transaction_pooler(mut self, behind_transaction_pooler: bool) -> Self {
        self.behind_transaction_pooler = behind_transaction_pooler;
        self
    }

    pub fn ssl(mut self, ssl: bool) -> Self {
        self.ssl = ssl;
        self
    }

    pub fn pool_settings(&self) -> PoolSettings {
        if self.behind_transaction_pooler {
            return PoolSettings {
                max_connections: TRANSACTION_POOLER_MAX_CONNECTIONS,
                statement_mode: StatementMode::Unnamed,
                verify_certificates: self.ssl,
                connect_timeout: CONNECT_TIMEOUT,
                checkout_timeout: CHECKOUT_TIMEOUT,
            };
        }

        PoolSettings {
            max_connections: DEFAULT_MAX_CONNECTIONS,
            statement_mode: StatementMode::Cached,
            verify_certificates: self.ssl,
            connect_timeout: CONNECT_TIMEOUT,
            checkout_timeout: CHECKOUT_TIMEOUT,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn database_name(&self) -> Option<String> {
        Url::parse(&self.url)
            .ok()
            .map(|url| url.path().trim_start_matches('/').to_owned())
    }

    /// The URL without `sslmode`: tokio-postgres refuses `verify-ca`/`verify-full`, and TLS is chosen by `ssl`.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn driver_url(&self) -> String {
        let Ok(mut url) = Url::parse(&self.url) else {
            return self.url.clone();
        };

        let kept: Vec<(String, String)> = url
            .query_pairs()
            .filter(|(key, _)| key != "sslmode")
            .map(|(key, value)| (key.into_owned(), value.into_owned()))
            .collect();

        if kept.is_empty() {
            url.set_query(None);
        } else {
            url.query_pairs_mut().clear().extend_pairs(kept);
        }

        url.into()
    }
}

impl fmt::Debug for Config {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Config")
            .field("url", &"<redacted>")
            .field("ssl", &self.ssl)
            .field("behind_transaction_pooler", &self.behind_transaction_pooler)
            .finish()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StatementMode {
    /// Named statements, prepared once per connection and reused.
    Cached,
    /// The unnamed statement, parsed and executed in one round trip, so nothing outlives a transaction.
    Unnamed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PoolSettings {
    pub max_connections: usize,
    pub statement_mode: StatementMode,
    pub verify_certificates: bool,
    pub connect_timeout: Duration,
    pub checkout_timeout: Duration,
}

/// A hosted database (Neon) says so in its URL; the docker one says nothing.
pub fn requires_tls(url: &str) -> bool {
    Url::parse(url).is_ok_and(|url| {
        url.query_pairs()
            .any(|(key, value)| key == "sslmode" && TLS_MODES.contains(&value.as_ref()))
    })
}
