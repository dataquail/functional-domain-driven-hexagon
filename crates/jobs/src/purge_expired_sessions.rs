use database::{Database, DatabaseFailure};
use tracing::Instrument;

/// Revoked rows stay 7 days as an audit trail; an expired, unrevoked row has no audit value. The
/// DELETE is idempotent, so a duplicated cron run deletes nothing the first did not.
const PURGE_EXPIRED_SESSIONS: &str = "
    DELETE FROM auth.sessions
    WHERE expires_at < now()
       OR (revoked_at IS NOT NULL AND revoked_at < now() - interval '7 days')
";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PurgeResult {
    pub rows_purged: u64,
}

pub async fn purge_expired_sessions(database: &Database) -> Result<PurgeResult, DatabaseFailure> {
    async {
        let rows_purged = database.exec(PURGE_EXPIRED_SESSIONS, &[]).await?;
        tracing::info!(
            rows_purged,
            "[jobs.purge-expired-sessions] purged expired/aged-out session row(s)"
        );
        Ok(PurgeResult { rows_purged })
    }
    .instrument(tracing::info_span!("jobs.purge-expired-sessions"))
    .await
}
