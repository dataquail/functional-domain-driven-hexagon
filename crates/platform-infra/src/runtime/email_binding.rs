use async_trait::async_trait;

/// What the Cloudflare `send_email` binding takes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EmailBindingMessage {
    pub from_email: String,
    pub from_name: String,
    pub to: String,
    pub subject: String,
    pub text: String,
    pub html: String,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EmailBindingRefused(pub String);

/// The Worker's `send_email` binding. Only a Worker has one, so a host without it cannot select
/// `MAILER=cloudflare`.
#[async_trait]
pub trait EmailBinding: Send + Sync + 'static {
    async fn send(&self, message: EmailBindingMessage) -> Result<(), EmailBindingRefused>;
}
