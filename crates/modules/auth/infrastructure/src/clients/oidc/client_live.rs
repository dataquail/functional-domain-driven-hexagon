use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use auth_domain::ports::clients::oidc_client::{
    AuthorizeRequest, AuthorizeUrlFailed, CodeExchangeFailed, CodeExchangeResult,
    EndSessionUrlFailed, OidcClient,
};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{Method, Request, header};
use kernel::ports::{Clock, Crypto};
use platform_infra::runtime::IssuerTransport;
use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};
use url::Url;

const SCOPE: &str = "openid email profile offline_access";
const RANDOM_BYTES: usize = 32;
const DISCOVERY_PATH: &str = ".well-known/openid-configuration";

/// The relying party's registration with the issuer.
pub struct OidcSettings {
    pub issuer: String,
    pub client_id: String,
    pub client_secret: String,
    pub redirect_uri: String,
    pub post_logout_redirect_uri: String,
}

#[derive(Debug, Clone, Deserialize)]
struct Discovery {
    issuer: String,
    authorization_endpoint: String,
    token_endpoint: String,
    end_session_endpoint: Option<String>,
}

#[derive(Debug, Deserialize)]
struct TokenResponse {
    id_token: Option<String>,
}

#[derive(Debug, Default, Deserialize)]
struct IssuerErrorDetail {
    error: Option<String>,
    error_description: Option<String>,
    code: Option<String>,
}

/// An authorization-code + PKCE relying party over `IssuerTransport`, with `client_secret_post`.
/// Discovery runs on first use, so the server boots while the issuer is unreachable.
pub struct OidcClientLive {
    settings: OidcSettings,
    transport: Arc<dyn IssuerTransport>,
    clock: Arc<dyn Clock>,
    crypto: Arc<dyn Crypto>,
    discovered: Mutex<Option<Discovery>>,
}

impl OidcClientLive {
    pub fn new(
        settings: OidcSettings,
        transport: Arc<dyn IssuerTransport>,
        clock: Arc<dyn Clock>,
        crypto: Arc<dyn Crypto>,
    ) -> Self {
        Self {
            settings,
            transport,
            clock,
            crypto,
            discovered: Mutex::new(None),
        }
    }

    async fn discovery(&self) -> Result<Discovery, String> {
        if let Some(cached) = self
            .discovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
        {
            return Ok(cached);
        }
        let url = format!(
            "{}/{DISCOVERY_PATH}",
            self.settings.issuer.trim_end_matches('/')
        );
        let request = Request::builder()
            .method(Method::GET)
            .uri(&url)
            .header(header::ACCEPT, "application/json")
            .body(Vec::new())
            .map_err(|error| error.to_string())?;
        let response = self
            .transport
            .fetch(request)
            .await
            .map_err(|error| error.to_string())?;
        if !response.status().is_success() {
            return Err(format!(
                "discovery answered {} from {url}",
                response.status()
            ));
        }
        let discovery: Discovery = serde_json::from_slice(response.body())
            .map_err(|error| format!("unreadable discovery document: {error}"))?;
        if discovery.issuer != self.settings.issuer {
            return Err(format!(
                "discovery issuer {} does not match {}",
                discovery.issuer, self.settings.issuer
            ));
        }
        *self
            .discovered
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(discovery.clone());
        Ok(discovery)
    }

    fn random_token(&self) -> String {
        URL_SAFE_NO_PAD.encode(self.crypto.random_bytes(RANDOM_BYTES))
    }

    async fn exchange(
        &self,
        callback_url: &str,
        expected_state: &str,
        code_verifier: &str,
    ) -> Result<CodeExchangeResult, CodeExchangeFailed> {
        let discovery = self.discovery().await.map_err(bare)?;
        let callback = Url::parse(callback_url).map_err(bare)?;
        let parameter = |name: &str| {
            callback
                .query_pairs()
                .find(|(key, _)| key == name)
                .map(|(_, value)| value.into_owned())
        };
        if let Some(error) = parameter("error") {
            return Err(exchange_failed(
                "authorization response from the server is an error",
                &IssuerErrorDetail {
                    error: Some(error),
                    error_description: parameter("error_description"),
                    code: None,
                },
            ));
        }
        if parameter("state").as_deref() != Some(expected_state) {
            return Err(bare("unexpected \"state\" response parameter value"));
        }
        let code = parameter("code").ok_or_else(|| bare("\"code\" response parameter missing"))?;
        let redirect_uri = callback_url
            .split_once('?')
            .map_or(callback_url, |(base, _)| base);
        let form = query(&[
            ("grant_type", "authorization_code"),
            ("code", &code),
            ("redirect_uri", redirect_uri),
            ("code_verifier", code_verifier),
            ("client_id", &self.settings.client_id),
            ("client_secret", &self.settings.client_secret),
        ]);
        let request = Request::builder()
            .method(Method::POST)
            .uri(&discovery.token_endpoint)
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded")
            .header(header::ACCEPT, "application/json")
            .body(form.into_bytes())
            .map_err(bare)?;
        let response = self.transport.fetch(request).await.map_err(bare)?;
        if !response.status().is_success() {
            return Err(exchange_failed(
                "server responded with an error in the response body",
                &serde_json::from_slice(response.body()).unwrap_or_default(),
            ));
        }
        let tokens: TokenResponse = serde_json::from_slice(response.body())
            .map_err(|error| bare(format!("unreadable token response: {error}")))?;
        let claims = tokens
            .id_token
            .as_deref()
            .map(|id_token| self.validated_claims(id_token, &discovery))
            .transpose()?;
        let subject = claims
            .as_ref()
            .and_then(|claims| claims.get("sub"))
            .and_then(Value::as_str)
            .ok_or_else(missing_subject)?
            .to_owned();
        let claim = |name: &str| claims.as_ref().and_then(|claims| claims.get(name));
        Ok(CodeExchangeResult {
            subject,
            email: claim("email").and_then(Value::as_str).map(str::to_owned),
            email_verified: claim("email_verified") == Some(&Value::Bool(true)),
            id_token: tokens.id_token,
        })
    }

    fn validated_claims(
        &self,
        id_token: &str,
        discovery: &Discovery,
    ) -> Result<Value, CodeExchangeFailed> {
        // The id_token arrives straight from the token endpoint over the issuer's own channel, so
        // its JWS signature is not checked (OIDC Core 3.1.3.7); iss, aud and exp still are.
        let payload = id_token
            .split('.')
            .nth(1)
            .and_then(|part| URL_SAFE_NO_PAD.decode(part).ok())
            .ok_or_else(|| bare("id_token is not a JWT"))?;
        let claims: Value = serde_json::from_slice(&payload)
            .map_err(|error| bare(format!("unreadable id_token claims: {error}")))?;
        if claims.get("iss").and_then(Value::as_str) != Some(discovery.issuer.as_str()) {
            return Err(bare("unexpected JWT \"iss\" (issuer) claim value"));
        }
        let client_id = self.settings.client_id.as_str();
        let audience_matches = match claims.get("aud") {
            Some(Value::String(audience)) => audience == client_id,
            Some(Value::Array(audiences)) => audiences
                .iter()
                .any(|audience| audience.as_str() == Some(client_id)),
            _ => false,
        };
        if !audience_matches {
            return Err(bare("unexpected JWT \"aud\" (audience) claim value"));
        }
        let now = self.clock.now().unix_timestamp();
        if !claims
            .get("exp")
            .and_then(Value::as_i64)
            .is_some_and(|expires| expires > now)
        {
            return Err(bare("unexpected JWT \"exp\" (expiration time) claim value"));
        }
        Ok(claims)
    }
}

/// `OIDC code exchange failed: <cause>`, then the issuer's `error — error_description — code` in
/// brackets when it sent any.
fn exchange_failed(cause: &str, detail: &IssuerErrorDetail) -> CodeExchangeFailed {
    let detail = [&detail.error, &detail.error_description, &detail.code]
        .into_iter()
        .flatten()
        .filter(|value| !value.is_empty())
        .map(String::as_str)
        .collect::<Vec<_>>()
        .join(" — ");
    let message = if detail.is_empty() {
        format!("OIDC code exchange failed: {cause}")
    } else {
        format!("OIDC code exchange failed: {cause} [{detail}]")
    };
    CodeExchangeFailed { message }
}

fn bare(cause: impl std::fmt::Display) -> CodeExchangeFailed {
    exchange_failed(&cause.to_string(), &IssuerErrorDetail::default())
}

fn missing_subject() -> CodeExchangeFailed {
    CodeExchangeFailed {
        message: "OIDC code exchange failed: id_token missing subject".to_owned(),
    }
}

fn query(pairs: &[(&str, &str)]) -> String {
    let mut serializer = url::form_urlencoded::Serializer::new(String::new());
    for (name, value) in pairs {
        serializer.append_pair(name, value);
    }
    serializer.finish()
}

fn with_query(endpoint: &str, pairs: &[(&str, &str)]) -> Result<String, String> {
    let mut url = Url::parse(endpoint).map_err(|error| error.to_string())?;
    {
        let mut existing = url.query_pairs_mut();
        for (name, value) in pairs {
            existing.append_pair(name, value);
        }
    }
    Ok(url.into())
}

#[async_trait]
impl OidcClient for OidcClientLive {
    #[tracing::instrument(name = "OidcClient.buildAuthorize", skip_all)]
    async fn build_authorize(&self) -> Result<AuthorizeRequest, AuthorizeUrlFailed> {
        let failed = |cause: String| AuthorizeUrlFailed {
            message: format!("Failed to build authorize URL: {cause}"),
        };
        let discovery = self.discovery().await.map_err(failed)?;
        let code_verifier = self.random_token();
        let code_challenge = URL_SAFE_NO_PAD.encode(Sha256::digest(code_verifier.as_bytes()));
        let state = self.random_token();
        let url = with_query(
            &discovery.authorization_endpoint,
            &[
                ("client_id", &self.settings.client_id),
                ("response_type", "code"),
                ("redirect_uri", &self.settings.redirect_uri),
                ("scope", SCOPE),
                ("code_challenge", &code_challenge),
                ("code_challenge_method", "S256"),
                ("state", &state),
                ("prompt", "login"),
            ],
        )
        .map_err(failed)?;
        Ok(AuthorizeRequest {
            url,
            state,
            code_verifier,
        })
    }

    #[tracing::instrument(name = "OidcClient.exchangeCode", skip_all)]
    async fn exchange_code(
        &self,
        callback_url: &str,
        expected_state: &str,
        code_verifier: &str,
    ) -> Result<CodeExchangeResult, CodeExchangeFailed> {
        self.exchange(callback_url, expected_state, code_verifier)
            .await
    }

    #[tracing::instrument(name = "OidcClient.buildEndSessionUrl", skip_all)]
    async fn build_end_session_url(
        &self,
        id_token_hint: Option<&str>,
    ) -> Result<String, EndSessionUrlFailed> {
        let failed = |cause: String| EndSessionUrlFailed {
            message: format!("Failed to build end session URL: {cause}"),
        };
        let discovery = self.discovery().await.map_err(failed)?;
        let endpoint = discovery
            .end_session_endpoint
            .ok_or_else(|| failed("the issuer has no end_session_endpoint".to_owned()))?;
        let mut pairs = vec![
            (
                "post_logout_redirect_uri",
                self.settings.post_logout_redirect_uri.as_str(),
            ),
            ("client_id", self.settings.client_id.as_str()),
        ];
        pairs.extend(id_token_hint.map(|hint| ("id_token_hint", hint)));
        with_query(&endpoint, &pairs).map_err(failed)
    }
}
