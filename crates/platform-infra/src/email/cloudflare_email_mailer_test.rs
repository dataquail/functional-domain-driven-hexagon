use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use kernel::ports::{MailMessage, Mailer};
use pretty_assertions::assert_eq;

use crate::email::CloudflareEmailMailer;
use crate::runtime::{EmailBinding, EmailBindingMessage, EmailBindingRefused};

#[derive(Default)]
struct RecordingBinding {
    sent: Mutex<Vec<EmailBindingMessage>>,
    refusal: Option<String>,
}

#[async_trait]
impl EmailBinding for RecordingBinding {
    async fn send(&self, message: EmailBindingMessage) -> Result<(), EmailBindingRefused> {
        if let Some(refusal) = &self.refusal {
            return Err(EmailBindingRefused(refusal.clone()));
        }
        self.sent.lock().unwrap().push(message);
        Ok(())
    }
}

fn message() -> MailMessage {
    MailMessage {
        to: "alice@example.com".to_owned(),
        subject: "Hi".to_owned(),
        text: "plain".to_owned(),
        html: "<p>html</p>".to_owned(),
    }
}

#[tokio::test]
async fn hands_the_binding_the_message_from_the_configured_sender() {
    let binding = Arc::new(RecordingBinding::default());
    let mailer = CloudflareEmailMailer::new(binding.clone(), "noreply@example.com", "Example");

    mailer.send(&message()).await.unwrap();

    assert_eq!(
        binding.sent.lock().unwrap().clone(),
        [EmailBindingMessage {
            from_email: "noreply@example.com".to_owned(),
            from_name: "Example".to_owned(),
            to: "alice@example.com".to_owned(),
            subject: "Hi".to_owned(),
            text: "plain".to_owned(),
            html: "<p>html</p>".to_owned(),
        }]
    );
}

#[tokio::test]
async fn fails_with_mail_delivery_error_when_the_binding_refuses() {
    let binding = Arc::new(RecordingBinding {
        refusal: Some("E_SENDER_NOT_VERIFIED".to_owned()),
        ..RecordingBinding::default()
    });
    let mailer = CloudflareEmailMailer::new(binding, "noreply@example.com", "Example");

    let refused = mailer.send(&message()).await.unwrap_err();

    assert_eq!(
        refused.message,
        "Email binding refused: E_SENDER_NOT_VERIFIED"
    );
}
