use database::rows::InvitationRow;
use kernel::ddd::{InvitationId, OrganizationId};
use organization_domain::invitation::root::InvitationRoot;
use platform_infra::database::ColumnMap;

pub const COLUMNS: &ColumnMap = &[
    ("id", "id"),
    ("token", "token"),
    ("organizationId", "organization_id"),
    ("inviteeEmail", "invitee_email"),
    ("acceptedAt", "accepted_at"),
    ("revokedAt", "revoked_at"),
];

pub fn to_domain(row: InvitationRow) -> InvitationRoot {
    InvitationRoot {
        id: InvitationId::new(row.id),
        organization_id: OrganizationId::new(row.organization_id),
        invitee_email: row.invitee_email,
        token: row.token,
        expires_at: row.expires_at,
        accepted_at: row.accepted_at,
        revoked_at: row.revoked_at,
        created_at: row.created_at,
    }
}

pub fn to_persistence(invitation: &InvitationRoot) -> InvitationRow {
    InvitationRow {
        id: invitation.id.into_uuid(),
        organization_id: invitation.organization_id.into_uuid(),
        invitee_email: invitation.invitee_email.clone(),
        token: invitation.token.clone(),
        expires_at: invitation.expires_at,
        accepted_at: invitation.accepted_at,
        revoked_at: invitation.revoked_at,
        created_at: invitation.created_at,
    }
}
