use pretty_assertions::assert_eq;

use crate::ports::{MailMessage, Mailer};
use crate::ready_executor::block_on;
use crate::testing::MailerFake;

#[test]
fn records_each_message_it_is_handed() {
    let mailer = MailerFake::new();
    let message = MailMessage {
        to: "alice@example.com".to_owned(),
        subject: "Hi".to_owned(),
        html: "<p>html</p>".to_owned(),
        text: "plain".to_owned(),
    };
    block_on(mailer.send(&message)).unwrap();
    assert_eq!(mailer.sent(), [message]);
}
