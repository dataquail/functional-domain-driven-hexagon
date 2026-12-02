use std::sync::Arc;

use async_trait::async_trait;
use axum::http::{Request, header};
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
use serde::Serialize;
use tracing::Instrument;
use url::Url;

use crate::runtime::HttpClient;

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct Address<'a> {
    email: &'a str,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "PascalCase")]
struct SendRequest<'a> {
    from: Address<'a>,
    to: [Address<'a>; 1],
    subject: &'a str,
    text: &'a str,
    #[serde(rename = "HTML")]
    html: &'a str,
}

/// `MAILER=mailpit`: Mailpit's HTTP send API; read what it delivered at `MAILPIT_URL`.
#[derive(Clone)]
pub struct MailpitMailer {
    client: Arc<dyn HttpClient>,
    send_url: Url,
    from_address: String,
    from_name: String,
}

impl MailpitMailer {
    pub fn new(
        client: Arc<dyn HttpClient>,
        mailpit_url: &Url,
        from_address: impl Into<String>,
        from_name: impl Into<String>,
    ) -> Result<Self, url::ParseError> {
        Ok(Self {
            client,
            send_url: mailpit_url.join("/api/v1/send")?,
            from_address: from_address.into(),
            from_name: from_name.into(),
        })
    }

    pub fn send_url(&self) -> &Url {
        &self.send_url
    }
}

fn failed(cause: impl std::fmt::Display) -> MailDeliveryError {
    MailDeliveryError::new(format!("Mailpit send failed: {cause}"))
}

#[async_trait]
impl Mailer for MailpitMailer {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError> {
        let body = SendRequest {
            from: Address {
                email: &self.from_address,
                name: Some(&self.from_name),
            },
            to: [Address {
                email: &message.to,
                name: None,
            }],
            subject: &message.subject,
            text: &message.text,
            html: &message.html,
        };
        async {
            let request = Request::post(self.send_url.as_str())
                .header(header::CONTENT_TYPE, "application/json")
                .body(serde_json::to_vec(&body).map_err(failed)?)
                .map_err(failed)?;
            let response = self.client.fetch(request).await.map_err(failed)?;
            if !response.status().is_success() {
                return Err(failed(format!("HTTP {}", response.status())));
            }
            Ok(())
        }
        .instrument(tracing::info_span!("MailpitMailer.send"))
        .await
    }
}
