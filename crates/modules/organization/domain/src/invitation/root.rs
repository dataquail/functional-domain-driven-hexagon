use kernel::ddd::{InvitationId, OrganizationId};
use time::OffsetDateTime;

/// `accepted_at` and `revoked_at` are terminal: once either is set the invitation moves no
/// further. "One open invitation per (organization, email)" is the invite command's lookup, not
/// an invariant here.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitationRoot {
    pub id: InvitationId,
    pub organization_id: OrganizationId,
    pub invitee_email: String,
    pub token: String,
    pub expires_at: OffsetDateTime,
    pub accepted_at: Option<OffsetDateTime>,
    pub revoked_at: Option<OffsetDateTime>,
    pub created_at: OffsetDateTime,
}
