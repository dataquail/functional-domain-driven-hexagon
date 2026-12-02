use std::sync::Arc;

use async_trait::async_trait;
use kernel::ports::{MailMessage, Mailer};
use organization_domain::invitation::errors::InvitationEmailUndelivered;
use organization_domain::ports::clients::invitation_mailer_client::{
    InvitationMailer, SendInvitationInput,
};
use time::{Month, OffsetDateTime, UtcOffset};

use super::invitation_email::invitation_email;

const SUBJECT: &str = "You're invited to join an organization";

fn month_abbreviation(month: Month) -> &'static str {
    match month {
        Month::January => "Jan",
        Month::February => "Feb",
        Month::March => "Mar",
        Month::April => "Apr",
        Month::May => "May",
        Month::June => "Jun",
        Month::July => "Jul",
        Month::August => "Aug",
        Month::September => "Sep",
        Month::October => "Oct",
        Month::November => "Nov",
        Month::December => "Dec",
    }
}

/// `Intl.DateTimeFormat("en-US", { dateStyle: "medium", timeStyle: "short" })` in UTC, which is
/// how the TS adapter labels the expiry: `Jan 8, 2026, 3:05 PM`, a narrow no-break space before
/// the meridiem.
fn expires_label(at: OffsetDateTime) -> String {
    let at = at.to_offset(UtcOffset::UTC);
    let month = month_abbreviation(at.month());
    let (hour, meridiem) = match at.hour() {
        0 => (12, "AM"),
        hour @ 1..=11 => (hour, "AM"),
        12 => (12, "PM"),
        hour => (hour - 12, "PM"),
    };
    format!(
        "{month} {}, {}, {hour}:{:02}\u{202f}{meridiem}",
        at.day(),
        at.year(),
        at.minute()
    )
}

/// Builds the accept link from the app's origin, renders the template and hands it to the mail
/// transport. A transport failure surfaces, so the reaction that sent it is retried.
pub struct InvitationMailerLive {
    mailer: Arc<dyn Mailer>,
    app_url: String,
}

impl InvitationMailerLive {
    pub fn new(mailer: Arc<dyn Mailer>, app_url: impl Into<String>) -> Self {
        Self {
            mailer,
            app_url: app_url.into(),
        }
    }
}

#[async_trait]
impl InvitationMailer for InvitationMailerLive {
    #[tracing::instrument(name = "InvitationMailer.send", skip_all)]
    async fn send(&self, input: &SendInvitationInput) -> Result<(), InvitationEmailUndelivered> {
        let accept_url = format!("{}/invitations/{}", self.app_url, input.token);
        let email = invitation_email(&accept_url, &expires_label(input.expires_at));
        self.mailer
            .send(&MailMessage {
                to: input.to.clone(),
                subject: SUBJECT.to_owned(),
                html: email.html,
                text: email.text,
            })
            .await
            .map_err(|error| InvitationEmailUndelivered {
                message: error.message,
            })
    }
}
