use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;

use crate::ports::{MailDeliveryError, MailMessage, Mailer};

/// Records every message handed to the transport, for a test to read back with [`MailerFake::sent`].
#[derive(Default)]
pub struct MailerFake {
    sent: Mutex<Vec<MailMessage>>,
}

impl MailerFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sent(&self) -> Vec<MailMessage> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl Mailer for MailerFake {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(message.clone());
        Ok(())
    }
}
