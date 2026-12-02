use std::sync::Arc;

use kernel::ports::Mailer;
use url::Url;

use crate::config::{Config, MailerKind};
use crate::email::{LogMailer, MailpitMailer};

/// `MAILER` names a transport this platform cannot build.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum MailerSelectionError {
    #[error(
        "MAILER=cloudflare needs the Worker's send_email binding, which this server does not have; use \"log\" or \"mailpit\""
    )]
    CloudflareUnavailable,
    #[error("MAILPIT_URL is not a URL: {0}")]
    InvalidMailpitUrl(String),
}

/// The one place that names every transport. Only a transport that costs money is wrapped in
/// `DailyCappedMailer`, and this platform has none yet.
pub fn mailer_live(
    config: &Config,
    client: reqwest::Client,
) -> Result<Arc<dyn Mailer>, MailerSelectionError> {
    match config.mailer {
        MailerKind::Log => Ok(Arc::new(LogMailer)),
        MailerKind::Mailpit => {
            let invalid =
                |error: url::ParseError| MailerSelectionError::InvalidMailpitUrl(error.to_string());
            let url = Url::parse(&config.mailpit_url).map_err(invalid)?;
            let mailer = MailpitMailer::new(
                client,
                &url,
                config.mail_from_address.clone(),
                config.mail_from_name.clone(),
            )
            .map_err(invalid)?;
            Ok(Arc::new(mailer))
        }
        MailerKind::Cloudflare => Err(MailerSelectionError::CloudflareUnavailable),
    }
}
