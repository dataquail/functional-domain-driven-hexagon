use std::sync::Arc;

use async_trait::async_trait;
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
use kernel::testing::MailerFake;
use organization_domain::invitation::errors::InvitationEmailUndelivered;
use organization_domain::ports::clients::invitation_mailer_client::{
    InvitationMailer, SendInvitationInput,
};
use pretty_assertions::assert_eq;
use time::macros::datetime;

use super::client_live::InvitationMailerLive;

const APP_URL: &str = "https://app.example.com";
const TOKEN: &str = "tok_abc-123_XYZ";

fn input(to: &str) -> SendInvitationInput {
    SendInvitationInput {
        to: to.to_owned(),
        token: TOKEN.to_owned(),
        expires_at: datetime!(2026-01-08 15:05 UTC),
    }
}

struct RelayDown;

#[async_trait]
impl Mailer for RelayDown {
    async fn send(&self, _message: &MailMessage) -> Result<(), MailDeliveryError> {
        Err(MailDeliveryError::new("relay down"))
    }
}

#[tokio::test]
async fn renders_the_template_and_forwards_the_accept_link_to_the_transport() {
    let transport = Arc::new(MailerFake::new());
    let mailer = InvitationMailerLive::new(transport.clone(), APP_URL);

    mailer.send(&input("alice@example.com")).await.unwrap();

    let expected_url = format!("{APP_URL}/invitations/{TOKEN}");
    let sent = transport.sent();
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].to, "alice@example.com");
    assert_eq!(sent[0].subject, "You're invited to join an organization");
    assert!(sent[0].html.contains(&expected_url));
    assert!(sent[0].text.contains(&expected_url));
}

#[tokio::test]
async fn labels_the_expiry_as_the_en_us_medium_date_and_short_time_in_utc() {
    let transport = Arc::new(MailerFake::new());
    let mailer = InvitationMailerLive::new(transport.clone(), APP_URL);

    mailer.send(&input("alice@example.com")).await.unwrap();
    mailer
        .send(&SendInvitationInput {
            expires_at: datetime!(2026-12-25 00:00 UTC),
            ..input("bob@example.com")
        })
        .await
        .unwrap();

    let sent = transport.sent();
    assert!(
        sent[0]
            .text
            .contains("expires on Jan 8, 2026, 3:05\u{202f}PM.")
    );
    assert!(
        sent[1]
            .text
            .contains("expires on Dec 25, 2026, 12:00\u{202f}AM.")
    );
}

#[tokio::test]
async fn surfaces_a_transport_failure_so_the_delivery_is_retried() {
    let mailer = InvitationMailerLive::new(Arc::new(RelayDown), APP_URL);

    assert_eq!(
        mailer.send(&input("bob@example.com")).await,
        Err(InvitationEmailUndelivered {
            message: "relay down".to_owned()
        })
    );
}
