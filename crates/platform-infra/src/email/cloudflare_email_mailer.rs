use std::sync::Arc;

use async_trait::async_trait;
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
use tracing::Instrument;

use crate::runtime::{EmailBinding, EmailBindingMessage};

/// `MAILER=cloudflare`: Cloudflare Email Service through the Worker's `send_email` binding.
pub struct CloudflareEmailMailer {
    binding: Arc<dyn EmailBinding>,
    from_address: String,
    from_name: String,
}

impl CloudflareEmailMailer {
    pub fn new(
        binding: Arc<dyn EmailBinding>,
        from_address: impl Into<String>,
        from_name: impl Into<String>,
    ) -> Self {
        Self {
            binding,
            from_address: from_address.into(),
            from_name: from_name.into(),
        }
    }
}

#[async_trait]
impl Mailer for CloudflareEmailMailer {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError> {
        self.binding
            .send(EmailBindingMessage {
                from_email: self.from_address.clone(),
                from_name: self.from_name.clone(),
                to: message.to.clone(),
                subject: message.subject.clone(),
                text: message.text.clone(),
                html: message.html.clone(),
            })
            .instrument(tracing::info_span!("CloudflareEmailMailer.send"))
            .await
            .map_err(|refused| MailDeliveryError::new(format!("Email binding refused: {refused}")))
    }
}
