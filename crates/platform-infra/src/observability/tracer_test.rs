use url::Url;

use crate::observability::{shut_down, tracer_provider};

#[tokio::test]
async fn exports_nothing_when_no_collector_is_configured() {
    assert!(
        tracer_provider(None, reqwest::Client::new())
            .unwrap()
            .is_none()
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn exports_to_the_collector_otlp_url_names() {
    let url = Url::parse("http://127.0.0.1:1/v1/traces").unwrap();
    let provider = tracer_provider(Some(&url), reqwest::Client::new()).unwrap();
    assert!(provider.is_some());
    if let Some(provider) = provider {
        tokio::time::timeout(std::time::Duration::from_secs(10), shut_down(provider))
            .await
            .unwrap();
    }
}
