use async_trait::async_trait;
use axum::http::{Request, Response};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the identity issuer could not be reached: {message}")]
pub struct IssuerTransportError {
    pub message: String,
}

/// How the OIDC client reaches the identity issuer: the network here, a service binding in a
/// Worker. A redirect is returned, never followed.
#[async_trait]
pub trait IssuerTransport: Send + Sync + 'static {
    async fn fetch(
        &self,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, IssuerTransportError>;
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct ReqwestIssuerTransport {
    client: reqwest::Client,
}

#[cfg(not(target_arch = "wasm32"))]
impl ReqwestIssuerTransport {
    pub fn new() -> Result<Self, IssuerTransportError> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(|client| Self { client })
            .map_err(unreachable_issuer)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn unreachable_issuer(error: reqwest::Error) -> IssuerTransportError {
    IssuerTransportError {
        message: error.to_string(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl IssuerTransport for ReqwestIssuerTransport {
    async fn fetch(
        &self,
        request: Request<Vec<u8>>,
    ) -> Result<Response<Vec<u8>>, IssuerTransportError> {
        let request = reqwest::Request::try_from(request.map(reqwest::Body::from))
            .map_err(unreachable_issuer)?;
        let response = self
            .client
            .execute(request)
            .await
            .map_err(unreachable_issuer)?;
        let mut builder = Response::builder().status(response.status());
        if let Some(headers) = builder.headers_mut() {
            headers.extend(response.headers().clone());
        }
        let body = response.bytes().await.map_err(unreachable_issuer)?;
        builder
            .body(body.to_vec())
            .map_err(|error| IssuerTransportError {
                message: error.to_string(),
            })
    }
}
