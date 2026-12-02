use std::sync::{Arc, Mutex, PoisonError};

use async_trait::async_trait;
use auth_domain::ports::clients::oidc_client::{CodeExchangeResult, OidcClient};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use http::{Request, Response, StatusCode};
use kernel::testing::{CryptoFake, FixedClock};
use platform_infra::runtime::{IssuerTransport, IssuerTransportError};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use url::Url;

use super::client_live::{OidcClientLive, OidcSettings};

const ISSUER: &str = "http://identity.internal/api/auth";
const REDIRECT_URI: &str = "http://localhost:3000/api/auth/callback";

/// Answers discovery and the token endpoint from a script, recording every URL it is asked for.
struct ScriptedTransport {
    requested: Mutex<Vec<String>>,
    token_response: (StatusCode, Value),
}

impl ScriptedTransport {
    fn new(token_response: (StatusCode, Value)) -> Arc<Self> {
        Arc::new(Self {
            requested: Mutex::new(Vec::new()),
            token_response,
        })
    }

    fn requested(&self) -> Vec<String> {
        self.requested
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

fn discovery_document() -> Value {
    json!({
        "issuer": ISSUER,
        "authorization_endpoint": format!("{ISSUER}/oauth2/authorize"),
        "token_endpoint": format!("{ISSUER}/oauth2/token"),
        "end_session_endpoint": format!("{ISSUER}/oauth2/end-session"),
        "jwks_uri": format!("{ISSUER}/jwks"),
    })
}

#[async_trait]
impl IssuerTransport for ScriptedTransport {
    async fn fetch(
        &self,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, IssuerTransportError> {
        let url = request.uri().to_string();
        self.requested
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(url.clone());
        let (status, body) = if url.ends_with("/.well-known/openid-configuration") {
            (StatusCode::OK, discovery_document())
        } else {
            self.token_response.clone()
        };
        Response::builder()
            .status(status)
            .body(body.to_string().into_bytes())
            .map_err(|error| IssuerTransportError {
                message: error.to_string(),
            })
    }
}

fn client(transport: Arc<ScriptedTransport>) -> OidcClientLive {
    OidcClientLive::new(
        OidcSettings {
            issuer: ISSUER.to_owned(),
            client_id: "app".to_owned(),
            client_secret: "secret".to_owned(),
            redirect_uri: REDIRECT_URI.to_owned(),
            post_logout_redirect_uri: "http://localhost:3000/".to_owned(),
        },
        transport,
        Arc::new(FixedClock::new()),
        Arc::new(CryptoFake::new()),
    )
}

fn id_token(claims: &Value) -> String {
    format!(
        "{}.{}.signature",
        URL_SAFE_NO_PAD.encode(br#"{"alg":"RS256"}"#),
        URL_SAFE_NO_PAD.encode(claims.to_string())
    )
}

fn claims(extra: &Value) -> Value {
    let mut claims = json!({
        "iss": ISSUER,
        "aud": "app",
        "sub": "identity-sub-1",
        "exp": 4_102_444_800_i64,
    });
    if let (Some(base), Some(extra)) = (claims.as_object_mut(), extra.as_object()) {
        base.extend(extra.clone());
    }
    claims
}

fn callback(state: &str) -> String {
    format!("{REDIRECT_URI}?code=the-code&state={state}")
}

#[tokio::test]
async fn discovers_the_issuer_through_the_transport_it_is_given() {
    let transport = ScriptedTransport::new((StatusCode::OK, json!({})));

    let authorize = client(Arc::clone(&transport))
        .build_authorize()
        .await
        .unwrap();

    assert_eq!(
        transport.requested(),
        [format!("{ISSUER}/.well-known/openid-configuration")]
    );
    let url = Url::parse(&authorize.url).unwrap();
    assert_eq!(
        format!("{}{}", url.origin().ascii_serialization(), url.path()),
        format!("{ISSUER}/oauth2/authorize")
    );
}

#[tokio::test]
async fn builds_a_pkce_s256_authorize_url_carrying_the_state_and_asking_for_a_fresh_login() {
    let authorize = client(ScriptedTransport::new((StatusCode::OK, json!({}))))
        .build_authorize()
        .await
        .unwrap();

    let url = Url::parse(&authorize.url).unwrap();
    let parameter = |name: &str| {
        url.query_pairs()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.into_owned())
    };
    let challenge = URL_SAFE_NO_PAD.encode(sha2_digest(&authorize.code_verifier));
    assert_eq!(parameter("code_challenge"), Some(challenge));
    assert_eq!(parameter("code_challenge_method").as_deref(), Some("S256"));
    assert_eq!(parameter("state"), Some(authorize.state));
    assert_eq!(parameter("prompt").as_deref(), Some("login"));
    assert_eq!(
        parameter("scope").as_deref(),
        Some("openid email profile offline_access")
    );
    assert_eq!(parameter("redirect_uri").as_deref(), Some(REDIRECT_URI));
}

fn sha2_digest(verifier: &str) -> Vec<u8> {
    use sha2::{Digest, Sha256};
    Sha256::digest(verifier.as_bytes()).to_vec()
}

#[tokio::test]
async fn discovers_once_and_reuses_the_configuration() {
    let transport = ScriptedTransport::new((StatusCode::OK, json!({})));
    let client = client(Arc::clone(&transport));

    client.build_authorize().await.unwrap();
    client.build_end_session_url(None).await.unwrap();

    assert_eq!(transport.requested().len(), 1);
}

#[tokio::test]
async fn exchanges_the_code_and_reads_subject_email_and_a_literal_true_email_verified() {
    let token = id_token(&claims(
        &json!({"email": "ada@example.com", "email_verified": true}),
    ));
    let transport = ScriptedTransport::new((StatusCode::OK, json!({ "id_token": token })));

    let result = client(transport)
        .exchange_code(&callback("s1"), "s1", "verifier")
        .await;

    assert_eq!(
        result,
        Ok(CodeExchangeResult {
            subject: "identity-sub-1".to_owned(),
            email: Some("ada@example.com".to_owned()),
            email_verified: true,
            id_token: Some(token),
        })
    );
}

#[tokio::test]
async fn treats_a_non_string_email_as_absent_and_a_non_true_email_verified_as_unverified() {
    let token = id_token(&claims(&json!({"email": 42, "email_verified": "true"})));
    let transport = ScriptedTransport::new((StatusCode::OK, json!({ "id_token": token })));

    let result = client(transport)
        .exchange_code(&callback("s1"), "s1", "verifier")
        .await
        .unwrap();

    assert_eq!((result.email, result.email_verified), (None, false));
}

#[tokio::test]
async fn refuses_a_callback_whose_state_does_not_match() {
    let transport = ScriptedTransport::new((StatusCode::OK, json!({})));

    let failure = client(transport)
        .exchange_code(&callback("forged"), "s1", "verifier")
        .await
        .unwrap_err();

    assert_eq!(
        failure.message,
        "OIDC code exchange failed: unexpected \"state\" response parameter value"
    );
}

#[tokio::test]
async fn carries_the_issuers_error_and_description_on_a_refused_exchange() {
    let transport = ScriptedTransport::new((
        StatusCode::BAD_REQUEST,
        json!({"error": "invalid_grant", "error_description": "code expired"}),
    ));

    let failure = client(transport)
        .exchange_code(&callback("s1"), "s1", "verifier")
        .await
        .unwrap_err();

    assert_eq!(
        failure.message,
        "OIDC code exchange failed: server responded with an error in the response body \
         [invalid_grant — code expired]"
    );
}

#[tokio::test]
async fn reports_a_missing_subject_when_the_issuer_returns_no_id_token() {
    let transport = ScriptedTransport::new((StatusCode::OK, json!({"access_token": "a"})));

    let failure = client(transport)
        .exchange_code(&callback("s1"), "s1", "verifier")
        .await
        .unwrap_err();

    assert_eq!(
        failure.message,
        "OIDC code exchange failed: id_token missing subject"
    );
}

#[tokio::test]
async fn refuses_an_id_token_from_another_issuer_for_another_audience_or_already_expired() {
    for (extra, claim) in [
        (json!({"iss": "http://evil.test"}), "iss"),
        (json!({"aud": ["other"]}), "aud"),
        (json!({"exp": 0}), "exp"),
    ] {
        let token = id_token(&claims(&extra));
        let transport = ScriptedTransport::new((StatusCode::OK, json!({ "id_token": token })));

        let failure = client(transport)
            .exchange_code(&callback("s1"), "s1", "verifier")
            .await
            .unwrap_err();

        assert!(
            failure.message.contains(&format!("\"{claim}\"")),
            "{claim}: {}",
            failure.message
        );
    }
}

#[tokio::test]
async fn builds_the_end_session_url_with_the_id_token_hint_when_there_is_one() {
    let client = client(ScriptedTransport::new((StatusCode::OK, json!({}))));

    let with_hint = client
        .build_end_session_url(Some("the-token"))
        .await
        .unwrap();
    let without = client.build_end_session_url(None).await.unwrap();

    assert_eq!(
        with_hint,
        format!(
            "{ISSUER}/oauth2/end-session?post_logout_redirect_uri=http%3A%2F%2Flocalhost%3A3000%2F\
             &client_id=app&id_token_hint=the-token"
        )
    );
    assert!(!without.contains("id_token_hint"));
}
