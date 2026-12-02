use std::sync::{Mutex, PoisonError};

use async_trait::async_trait;
use organization_domain::invitation::errors::InvitationEmailUndelivered;
use organization_domain::ports::clients::invitation_mailer_client::{
    InvitationMailer, SendInvitationInput,
};

/// Records every invitation it is asked to send.
#[derive(Default)]
pub struct InvitationMailerFake {
    sent: Mutex<Vec<SendInvitationInput>>,
}

impl InvitationMailerFake {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn sent(&self) -> Vec<SendInvitationInput> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }
}

#[async_trait]
impl InvitationMailer for InvitationMailerFake {
    async fn send(&self, input: &SendInvitationInput) -> Result<(), InvitationEmailUndelivered> {
        self.sent
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(input.clone());
        Ok(())
    }
}
