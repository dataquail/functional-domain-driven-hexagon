use todos_domain::ports::clients::mailer_client::MailerClient;

pub struct MailerClientLive;

impl MailerClient for MailerClientLive {
    fn send(&self, to: &str) {
        let _ = to;
    }
}
