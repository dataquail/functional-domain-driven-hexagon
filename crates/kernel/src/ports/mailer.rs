use async_trait::async_trait;

/// A rendered message: rendering belongs to the module that sends it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailMessage {
    /// An RFC 5322 address or `Display Name <address>`.
    pub to: String,
    pub subject: String,
    pub html: String,
    /// The plaintext alternative, always present.
    pub text: String,
}

/// A transport could not hand a message off. Callers decide policy: an invitation already
/// committed logs and swallows it.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("MailDeliveryError: {message}")]
pub struct MailDeliveryError {
    pub message: String,
}

impl MailDeliveryError {
    pub const TAG: &'static str = "MailDeliveryError";

    pub fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// The outbound email transport port.
#[async_trait]
pub trait Mailer: Send + Sync + 'static {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError>;
}
