use kernel::ports::{MailMessage, Mailer};

use crate::email::LogMailer;

#[tokio::test]
async fn never_fails() {
    let message = MailMessage {
        to: "alice@example.com".to_owned(),
        subject: "Hi".to_owned(),
        html: "<p>html</p>".to_owned(),
        text: "plain".to_owned(),
    };
    assert!(LogMailer.send(&message).await.is_ok());
}
