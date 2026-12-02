pub trait MailerClient {
    fn send(&self, to: &str);
}
