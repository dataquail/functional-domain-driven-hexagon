use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Where to send the browser, and the two values the callback must see again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthorizeRequest {
    pub url: String,
    pub state: String,
    pub code_verifier: String,
}

/// Who the issuer says signed in. `id_token` is kept as the end-session hint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodeExchangeResult {
    pub subject: String,
    pub email: Option<String>,
    pub email_verified: bool,
    pub id_token: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct AuthorizeUrlFailed {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct CodeExchangeFailed {
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[error("{message}")]
pub struct EndSessionUrlFailed {
    pub message: String,
}

/// The relying-party half of OIDC: used by login, callback and logout alone. Once a session row
/// exists the issuer is not consulted again.
#[async_trait]
pub trait OidcClient: Send + Sync + 'static {
    async fn build_authorize(&self) -> Result<AuthorizeRequest, AuthorizeUrlFailed>;

    /// `callback_url` is the registered redirect URI carrying the issuer's query string.
    async fn exchange_code(
        &self,
        callback_url: &str,
        expected_state: &str,
        code_verifier: &str,
    ) -> Result<CodeExchangeResult, CodeExchangeFailed>;

    async fn build_end_session_url(
        &self,
        id_token_hint: Option<&str>,
    ) -> Result<String, EndSessionUrlFailed>;
}
