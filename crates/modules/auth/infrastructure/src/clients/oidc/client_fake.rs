use async_trait::async_trait;
use auth_domain::ports::clients::oidc_client::{
    AuthorizeRequest, AuthorizeUrlFailed, CodeExchangeFailed, CodeExchangeResult,
    EndSessionUrlFailed, OidcClient,
};

pub const FAKE_AUTHORIZE_URL: &str = "http://identity.test/oauth2/authorize";
pub const FAKE_END_SESSION_URL: &str = "http://identity.test/oauth2/end-session";

/// A scripted `OidcClient`: a fixed authorize request, and an exchange answering what the test
/// gives it whatever the callback carries.
pub struct OidcClientFake {
    exchange: Result<CodeExchangeResult, CodeExchangeFailed>,
}

impl OidcClientFake {
    pub fn signing_in(result: CodeExchangeResult) -> Self {
        Self {
            exchange: Ok(result),
        }
    }

    pub fn failing_exchange(message: &str) -> Self {
        Self {
            exchange: Err(CodeExchangeFailed {
                message: message.to_owned(),
            }),
        }
    }
}

#[async_trait]
impl OidcClient for OidcClientFake {
    async fn build_authorize(&self) -> Result<AuthorizeRequest, AuthorizeUrlFailed> {
        Ok(AuthorizeRequest {
            url: format!("{FAKE_AUTHORIZE_URL}?state=fake-state"),
            state: "fake-state".to_owned(),
            code_verifier: "fake-verifier".to_owned(),
        })
    }

    async fn exchange_code(
        &self,
        _callback_url: &str,
        _expected_state: &str,
        _code_verifier: &str,
    ) -> Result<CodeExchangeResult, CodeExchangeFailed> {
        self.exchange.clone()
    }

    async fn build_end_session_url(
        &self,
        id_token_hint: Option<&str>,
    ) -> Result<String, EndSessionUrlFailed> {
        Ok(match id_token_hint {
            Some(hint) => format!("{FAKE_END_SESSION_URL}?id_token_hint={hint}"),
            None => FAKE_END_SESSION_URL.to_owned(),
        })
    }
}
