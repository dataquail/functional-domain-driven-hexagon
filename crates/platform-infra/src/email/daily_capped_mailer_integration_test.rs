use database::Database;
use kernel::ports::{MailDeliveryError, MailMessage, Mailer};
use kernel::testing::MailerFake;
use pretty_assertions::assert_eq;

use crate::email::DailyCappedMailer;
use crate::test_fixtures::emptied;

fn message(to: &str) -> MailMessage {
    MailMessage {
        to: to.to_owned(),
        subject: "Hi".to_owned(),
        html: "<p>html</p>".to_owned(),
        text: "plain".to_owned(),
    }
}

async fn send_all(
    database: &Database,
    daily_cap: i32,
    recipients: &[&str],
) -> (Vec<String>, Vec<Result<(), MailDeliveryError>>) {
    let mailer = DailyCappedMailer::new(MailerFake::new(), database.clone(), daily_cap);
    let mut outcomes = Vec::new();
    for to in recipients {
        outcomes.push(mailer.send(&message(to)).await);
    }
    let sent = recorded(&mailer);
    (sent, outcomes)
}

fn recorded(mailer: &DailyCappedMailer<MailerFake>) -> Vec<String> {
    mailer
        .transport()
        .sent()
        .into_iter()
        .map(|sent| sent.to)
        .collect()
}

async fn todays_count(database: &Database) -> i32 {
    let row: Option<(i32,)> = database
        .maybe_row(
            "SELECT sent FROM platform.mail_daily_counts WHERE day = current_date",
            &[],
        )
        .await
        .unwrap();
    row.map_or(0, |(sent,)| sent)
}

#[tokio::test]
async fn sends_until_the_days_cap_and_refuses_every_send_after_it() {
    let database = emptied(&["platform.mail_daily_counts"]).await;
    let (sent, outcomes) = send_all(
        &database,
        2,
        &["a@example.com", "b@example.com", "c@example.com"],
    )
    .await;
    assert_eq!(sent, ["a@example.com", "b@example.com"]);
    assert_eq!(
        outcomes,
        [
            Ok(()),
            Ok(()),
            Err(MailDeliveryError::new(
                "The daily cap of 2 emails is reached"
            ))
        ]
    );
    assert_eq!(todays_count(&database).await, 2);
}

#[tokio::test]
async fn keeps_counting_across_mailers_built_on_the_same_day() {
    let database = emptied(&["platform.mail_daily_counts"]).await;
    let (first, _) = send_all(&database, 2, &["a@example.com"]).await;
    let (second, _) = send_all(&database, 2, &["b@example.com", "c@example.com"]).await;
    assert_eq!([first, second].concat(), ["a@example.com", "b@example.com"]);
}

#[tokio::test]
async fn sends_nothing_when_the_cap_is_zero() {
    let database = emptied(&["platform.mail_daily_counts"]).await;
    let (sent, outcomes) = send_all(&database, 0, &["a@example.com"]).await;
    assert_eq!(sent, Vec::<String>::new());
    assert!(outcomes[0].is_err());
}
