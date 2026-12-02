use std::sync::{Arc, Mutex};

use axum::Router;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::post;
use kernel::ports::{MailMessage, Mailer};
use pretty_assertions::assert_eq;
use serde_json::{Value, json};
use url::Url;

use crate::email::MailpitMailer;
use crate::runtime::ReqwestHttpClient;

type Received = Arc<Mutex<Vec<(String, Value)>>>;

async fn mailpit_answering(status: StatusCode) -> (Url, Received) {
    let received: Received = Arc::default();
    let app = Router::new()
        .route(
            "/api/v1/send",
            post(
                move |State(received): State<Received>, uri: axum::http::Uri, body: String| async move {
                    let body = serde_json::from_str(&body).unwrap();
                    received.lock().unwrap().push((uri.path().to_owned(), body));
                    status
                },
            ),
        )
        .with_state(Arc::clone(&received));
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = Url::parse(&format!("http://{}", listener.local_addr().unwrap())).unwrap();
    tokio::spawn(async move { axum::serve(listener, app).await });
    (url, received)
}

fn message() -> MailMessage {
    MailMessage {
        to: "alice@example.com".to_owned(),
        subject: "Hi".to_owned(),
        html: "<p>html</p>".to_owned(),
        text: "plain".to_owned(),
    }
}

fn mailer(url: &Url) -> MailpitMailer {
    MailpitMailer::new(
        Arc::new(ReqwestHttpClient::new().unwrap()),
        url,
        "noreply@example.com",
        "Example",
    )
    .unwrap()
}

#[tokio::test]
async fn posts_the_message_to_mailpits_send_api_from_the_configured_sender() {
    let (url, received) = mailpit_answering(StatusCode::OK).await;
    mailer(&url).send(&message()).await.unwrap();
    assert_eq!(
        received.lock().unwrap().clone(),
        [(
            "/api/v1/send".to_owned(),
            json!({
                "From": {"Email": "noreply@example.com", "Name": "Example"},
                "To": [{"Email": "alice@example.com"}],
                "Subject": "Hi",
                "Text": "plain",
                "HTML": "<p>html</p>",
            })
        )]
    );
}

#[tokio::test]
async fn fails_with_mail_delivery_error_when_mailpit_refuses_the_message() {
    let (url, _) = mailpit_answering(StatusCode::BAD_REQUEST).await;
    let refused = mailer(&url).send(&message()).await.unwrap_err();
    assert!(
        refused.message.starts_with("Mailpit send failed: "),
        "{refused}"
    );
}

#[test]
fn sends_to_the_api_path_whatever_path_mailpit_url_names() {
    let url = Url::parse("http://mailpit.test:8025/ui").unwrap();
    assert_eq!(
        mailer(&url).send_url().as_str(),
        "http://mailpit.test:8025/api/v1/send"
    );
}
