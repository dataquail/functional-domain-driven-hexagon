use pretty_assertions::assert_eq;

use crate::ports::{MailMessage, Mailer};
use crate::testing::MailerFake;

#[tokio::test]
async fn records_each_message_it_is_handed() {
    let mailer = MailerFake::new();
    let message = MailMessage {
        to: "alice@example.com".to_owned(),
        subject: "Hi".to_owned(),
        html: "<p>html</p>".to_owned(),
        text: "plain".to_owned(),
    };
    mailer.send(&message).await.unwrap();
    assert_eq!(mailer.sent(), [message]);
}
