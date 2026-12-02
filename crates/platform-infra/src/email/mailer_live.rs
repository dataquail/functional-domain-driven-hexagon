use std::sync::Arc;

use database::Database;
use kernel::ports::Mailer;
use url::Url;

use crate::config::{Config, MailerKind};
use crate::email::{CloudflareEmailMailer, DailyCappedMailer, LogMailer, MailpitMailer};
use crate::runtime::{EmailBinding, HttpClient};

/// `MAILER` names a transport this host cannot build.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MailerSelectionError {
    #[error(
        "MAILER=cloudflare needs the Worker's EMAIL binding; use \"log\" or \"mailpit\" without it"
    )]
    CloudflareUnavailable,
    #[error("MAILPIT_URL is not a URL: {0}")]
    InvalidMailpitUrl(String),
}

/// What a host hands the transports: outbound HTTP, the `send_email` binding when it has one, and
/// the database the daily cap counts in.
pub struct MailerReach {
    pub http: Arc<dyn HttpClient>,
    pub email_binding: Option<Arc<dyn EmailBinding>>,
    pub database: Database,
}

/// The one place that names every transport; only the one that costs money is capped.
pub fn mailer_live(
    config: &Config,
    reach: MailerReach,
) -> Result<Arc<dyn Mailer>, MailerSelectionError> {
    match config.mailer {
        MailerKind::Log => Ok(Arc::new(LogMailer)),
        MailerKind::Mailpit => {
            let invalid =
                |error: url::ParseError| MailerSelectionError::InvalidMailpitUrl(error.to_string());
            let url = Url::parse(&config.mailpit_url).map_err(invalid)?;
            let mailer = MailpitMailer::new(
                reach.http,
                &url,
                config.mail_from_address.clone(),
                config.mail_from_name.clone(),
            )
            .map_err(invalid)?;
            Ok(Arc::new(mailer))
        }
        MailerKind::Cloudflare => {
            let binding = reach
                .email_binding
                .ok_or(MailerSelectionError::CloudflareUnavailable)?;
            let transport = CloudflareEmailMailer::new(
                binding,
                config.mail_from_address.clone(),
                config.mail_from_name.clone(),
            );
            let daily_cap = i32::try_from(config.mail_daily_cap).unwrap_or(i32::MAX);
            Ok(Arc::new(DailyCappedMailer::new(
                transport,
                reach.database,
                daily_cap,
            )))
        }
    }
}
