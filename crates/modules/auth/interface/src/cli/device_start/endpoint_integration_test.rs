use contracts::cli_auth::DeviceStartResponse;
use test_support::server::ServerSuite;

use crate::http::set_cookie_util::encode_uri_component;

const SUITE: ServerSuite = ServerSuite::new(&["auth.device_grants"]);

fn is_user_code(code: &str) -> bool {
    let unambiguous = |half: &str| {
        half.len() == 4
            && half
                .bytes()
                .all(|byte| byte.is_ascii_uppercase() || (b'2'..=b'9').contains(&byte))
    };
    matches!(code.split_once('-'), Some((left, right)) if unambiguous(left) && unambiguous(right))
}

#[tokio::test]
async fn returns_device_user_codes_and_a_verification_url() {
    let server = SUITE.start().await;

    let started: DeviceStartResponse = server
        .client
        .endpoint("cliAuth", "deviceStart")
        .send()
        .await
        .unwrap();

    assert!(!started.device_code.is_empty());
    assert!(is_user_code(&started.user_code), "{}", started.user_code);
    assert!(started.verification_uri.ends_with("/device"));
    assert!(
        started
            .verification_uri_complete
            .contains(&encode_uri_component(&started.user_code))
    );
    assert!(started.interval > 0);
    assert!(started.expires_in > 0);
}
