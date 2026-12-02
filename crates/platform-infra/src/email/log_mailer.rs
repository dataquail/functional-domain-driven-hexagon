use async_trait::async_trait;
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};

/// `MAILER=log`: one structured line per send, the plaintext in full so a link is recoverable.
#[derive(Debug, Clone, Copy, Default)]
pub struct LogMailer;

#[async_trait]
impl Mailer for LogMailer {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError> {
        tracing::info!(
            to = %message.to,
            subject = %message.subject,
            text = %message.text,
            "Mailer.send"
        );
        Ok(())
    }
}
