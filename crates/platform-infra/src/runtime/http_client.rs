use async_trait::async_trait;
use axum::http::{Request, Response};

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("the request could not be sent: {message}")]
pub struct HttpClientError {
    pub message: String,
}

/// Outbound HTTP for every adapter that calls another system (the identity issuer, Stripe,
/// Mailpit): reqwest natively, `fetch` or a service binding in a Worker. A redirect is returned,
/// never followed.
#[async_trait]
pub trait HttpClient: Send + Sync + 'static {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError>;
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(Debug, Clone)]
pub struct ReqwestHttpClient {
    client: reqwest::Client,
}

#[cfg(not(target_arch = "wasm32"))]
impl ReqwestHttpClient {
    pub fn new() -> Result<Self, HttpClientError> {
        reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map(|client| Self { client })
            .map_err(unsent)
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn unsent(error: reqwest::Error) -> HttpClientError {
    HttpClientError {
        message: error.to_string(),
    }
}

#[cfg(not(target_arch = "wasm32"))]
#[async_trait]
impl HttpClient for ReqwestHttpClient {
    async fn fetch(&self, request: Request<Vec<u8>>) -> Result<Response<Vec<u8>>, HttpClientError> {
        let request =
            reqwest::Request::try_from(request.map(reqwest::Body::from)).map_err(unsent)?;
        let response = self.client.execute(request).await.map_err(unsent)?;
        let mut builder = Response::builder().status(response.status());
        if let Some(headers) = builder.headers_mut() {
            headers.extend(response.headers().clone());
        }
        let body = response.bytes().await.map_err(unsent)?;
        builder
            .body(body.to_vec())
            .map_err(|error| HttpClientError {
                message: error.to_string(),
            })
    }
}
