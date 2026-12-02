use axum::Router;
use axum::http::{Request, StatusCode, header};
use axum::response::Redirect;
use axum::routing::{get, post};
use pretty_assertions::assert_eq;

use crate::runtime::{IssuerTransport, ReqwestIssuerTransport};

async fn issuer() -> String {
    let app = Router::new()
        .route("/authorize", get(|| async { Redirect::to("/elsewhere") }))
        .route(
            "/token",
            post(|body: String| async move { format!("got {body}") }),
        );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let origin = format!("http://{}", listener.local_addr().unwrap());
    tokio::spawn(async move { axum::serve(listener, app).await });
    origin
}

#[tokio::test]
async fn returns_a_redirect_instead_of_following_it() {
    let origin = issuer().await;
    let request = Request::get(format!("{origin}/authorize"))
        .body(Vec::new())
        .unwrap();
    let response = ReqwestIssuerTransport::new()
        .unwrap()
        .fetch(request)
        .await
        .unwrap();
    assert_eq!(response.status(), StatusCode::SEE_OTHER);
    assert_eq!(response.headers()[header::LOCATION], "/elsewhere");
}

#[tokio::test]
async fn carries_the_body_both_ways() {
    let origin = issuer().await;
    let request = Request::post(format!("{origin}/token"))
        .body(b"code=abc".to_vec())
        .unwrap();
    let response = ReqwestIssuerTransport::new()
        .unwrap()
        .fetch(request)
        .await
        .unwrap();
    assert_eq!(response.into_body(), b"got code=abc");
}
