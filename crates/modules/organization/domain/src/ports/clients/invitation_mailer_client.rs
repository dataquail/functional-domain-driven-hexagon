use async_trait::async_trait;
use time::OffsetDateTime;

use crate::invitation::errors::InvitationEmailUndelivered;

/// `token` is the bearer secret the invitee presents; the adapter composes the accept link.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SendInvitationInput {
    pub to: String,
    pub token: String,
    pub expires_at: OffsetDateTime,
}

/// "Send the invitation email": the link's shape, the message and the transport are the
/// adapter's.
#[async_trait]
pub trait InvitationMailer: Send + Sync + 'static {
    async fn send(&self, input: &SendInvitationInput) -> Result<(), InvitationEmailUndelivered>;
}
