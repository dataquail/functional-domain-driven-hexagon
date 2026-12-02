use async_trait::async_trait;
use database::{Database, DatabaseFailure};
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};

const CLAIM_TODAYS_SEND: &str = "
    INSERT INTO platform.mail_daily_counts (day, sent)
    SELECT current_date, 1 WHERE $1::integer > 0
    ON CONFLICT (day) DO UPDATE SET sent = platform.mail_daily_counts.sent + 1
    WHERE platform.mail_daily_counts.sent < $1::integer
    RETURNING sent
";

/// Counts each send against today's row and refuses once the cap is reached. A send the
/// transport then refuses still counts, which errs toward sending less.
pub struct DailyCappedMailer<M> {
    transport: M,
    database: Database,
    daily_cap: i32,
}

impl<M: Mailer> DailyCappedMailer<M> {
    pub fn new(transport: M, database: Database, daily_cap: i32) -> Self {
        Self {
            transport,
            database,
            daily_cap,
        }
    }

    pub fn transport(&self) -> &M {
        &self.transport
    }
}

fn failure_tag(failure: &DatabaseFailure) -> &'static str {
    match failure {
        DatabaseFailure::Unavailable(_) => database::DatabaseUnavailable::TAG,
        DatabaseFailure::Error(_) | DatabaseFailure::Defect(_) => database::DatabaseError::TAG,
    }
}

#[async_trait]
impl<M: Mailer> Mailer for DailyCappedMailer<M> {
    async fn send(&self, message: &MailMessage) -> Result<(), MailDeliveryError> {
        let claimed: Vec<(i32,)> = self
            .database
            .rows(CLAIM_TODAYS_SEND, &[&self.daily_cap])
            .await
            .map_err(|failure| {
                MailDeliveryError::new(format!(
                    "Could not count today's sends: {}",
                    failure_tag(&failure)
                ))
            })?;
        if claimed.len() != 1 {
            return Err(MailDeliveryError::new(format!(
                "The daily cap of {} emails is reached",
                self.daily_cap
            )));
        }
        self.transport.send(message).await
    }
}
