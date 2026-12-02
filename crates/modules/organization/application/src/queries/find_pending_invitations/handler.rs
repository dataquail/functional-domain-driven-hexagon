use cqrs::HandlerResult;
use database::rows::InvitationRow;
use database::{Database, translate_database_errors};
use kernel::ddd::InvitationId;
use kernel::ports::Clock;

use super::query::{FindPendingInvitationsQuery, PendingInvitationStatus, PendingInvitationView};

#[tracing::instrument(name = "findPendingInvitationsHandler", skip_all)]
pub async fn find_pending_invitations_handler(
    database: &Database,
    clock: &dyn Clock,
    query: FindPendingInvitationsQuery,
) -> HandlerResult<FindPendingInvitationsQuery> {
    let rows: Vec<InvitationRow> = database
        .rows(
            r#"SELECT * FROM "organization".invitations
               WHERE organization_id = $1 AND accepted_at IS NULL AND revoked_at IS NULL
               ORDER BY created_at DESC"#,
            &[&query.organization_id.into_uuid()],
        )
        .await
        .map_err(translate_database_errors)?;
    let now = clock.now();
    Ok(rows
        .into_iter()
        .map(|row| PendingInvitationView {
            invitation_id: InvitationId::new(row.id),
            invitee_email: row.invitee_email,
            status: if row.expires_at <= now {
                PendingInvitationStatus::Expired
            } else {
                PendingInvitationStatus::Pending
            },
            expires_at: row.expires_at,
            created_at: row.created_at,
        })
        .collect())
}
