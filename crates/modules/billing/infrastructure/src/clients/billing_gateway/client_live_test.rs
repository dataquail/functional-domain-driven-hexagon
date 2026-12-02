use std::sync::{Arc, Mutex};

use billing_domain::ports::clients::billing_gateway_client::{
    BillingGateway, CancelSubscriptionInput, CancelSubscriptionResult, CreateCustomerInput,
    CreateSubscriptionInput, SubscriptionState, VerifyWebhookInput,
};
use billing_domain::subscription::errors::{BillingGatewayUnavailable, InvalidWebhookSignature};
use billing_domain::webhook_event::stripe_webhook_value_object::{
    InvoiceEventType, StripeInvoiceReference, StripeInvoiceWebhookEvent,
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, SubscriptionEventType, UnknownEventType,
};
use hmac::{Hmac, KeyInit, Mac};
use kernel::ddd::OrganizationId;
use kernel::testing::{CryptoFake, FixedClock};
use platform_infra::runtime::ReqwestHttpClient;
use pretty_assertions::assert_eq;
use sha2::Sha256;
use time::OffsetDateTime;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use uuid::Uuid;

use super::client_live::{BillingGatewayLive, StripeSettings, verify_signature};

const WEBHOOK_SECRET: &str = "whsec_test";
const SIGNED_AT: i64 = 1_700_000_000;

/// Stripe's reference signer (stripe-node 22.3.0 `generateTestHeaderString`, cross-checked with
/// `openssl dgst -sha256 -hmac`) over this payload, secret and timestamp.
const VECTOR_PAYLOAD: &str = "{\n  \"id\": \"evt_test_webhook\",\n  \"object\": \"event\"\n}";
const VECTOR_SECRET: &str = "whsec_test_secret";
const VECTOR_HEADER: &str =
    "t=1700000000,v1=4f1cd7feda9826e746b7d482c4badebb657398df1099e1046364f6196a230150";
const VECTOR_SIGNATURE: &str = "4f1cd7feda9826e746b7d482c4badebb657398df1099e1046364f6196a230150";

fn at(seconds: i64) -> OffsetDateTime {
    OffsetDateTime::from_unix_timestamp(seconds).unwrap()
}

fn gateway(api_base: &str) -> BillingGatewayLive {
    BillingGatewayLive::new(
        Arc::new(ReqwestHttpClient::new().unwrap()),
        StripeSettings::new("sk_test", WEBHOOK_SECRET, "price_test").with_api_base(api_base),
        Arc::new(FixedClock::at(at(SIGNED_AT + 10))),
        Arc::new(CryptoFake::new()),
    )
}

fn sign(payload: &str) -> String {
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(WEBHOOK_SECRET.as_bytes()).unwrap();
    mac.update(format!("{SIGNED_AT}.{payload}").as_bytes());
    let digest: String = mac
        .finalize()
        .into_bytes()
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    format!("t={SIGNED_AT},v1={digest}")
}

async fn verify(payload: serde_json::Value) -> StripeWebhookEvent {
    let payload = payload.to_string();
    gateway(STRIPE_UNUSED)
        .verify_and_parse_webhook(VerifyWebhookInput {
            signature: sign(&payload),
            payload,
        })
        .await
        .unwrap()
}

const STRIPE_UNUSED: &str = "http://127.0.0.1:9";

#[tokio::test]
async fn rejects_a_payload_whose_signature_doesnt_verify_as_invalid_webhook_signature() {
    let error = gateway(STRIPE_UNUSED)
        .verify_and_parse_webhook(VerifyWebhookInput {
            payload: "{}".to_owned(),
            signature: "t=1,v1=deadbeef".to_owned(),
        })
        .await
        .unwrap_err();

    assert_eq!(
        error,
        InvalidWebhookSignature {
            message: "Stripe webhook signature verification failed: No signatures found \
                      matching the expected signature for payload."
                .to_owned()
        }
    );
}

#[tokio::test]
async fn maps_a_subscription_event_reading_current_period_end_off_the_top_level() {
    let event = verify(serde_json::json!({
        "id": "evt_1",
        "type": "customer.subscription.updated",
        "data": { "object": { "id": "sub_1", "status": "active", "current_period_end": 1_700_000_000 } },
    }))
    .await;

    assert_eq!(
        event,
        StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
            event_id: "evt_1".to_owned(),
            kind: SubscriptionEventType::Updated,
            subscription: StripeSubscriptionSnapshot {
                stripe_subscription_id: "sub_1".to_owned(),
                status: "active".to_owned(),
                current_period_end: Some(at(1_700_000_000)),
            },
        })
    );
}

#[tokio::test]
async fn falls_back_to_items_data_0_current_period_end_when_the_top_level_is_absent() {
    let event = verify(serde_json::json!({
        "id": "evt_2",
        "type": "customer.subscription.created",
        "data": { "object": {
            "id": "sub_2",
            "status": "trialing",
            "items": { "data": [{ "current_period_end": 1_800_000_000 }] },
        } },
    }))
    .await;

    assert_eq!(
        event,
        StripeWebhookEvent::Subscription(StripeSubscriptionWebhookEvent {
            event_id: "evt_2".to_owned(),
            kind: SubscriptionEventType::Created,
            subscription: StripeSubscriptionSnapshot {
                stripe_subscription_id: "sub_2".to_owned(),
                status: "trialing".to_owned(),
                current_period_end: Some(at(1_800_000_000)),
            },
        })
    );
}

#[tokio::test]
async fn reduces_an_invoice_event_to_just_its_subscription_reference() {
    let event = verify(serde_json::json!({
        "id": "evt_3",
        "type": "invoice.paid",
        "data": { "object": { "id": "in_1", "subscription": "sub_3" } },
    }))
    .await;

    assert_eq!(
        event,
        StripeWebhookEvent::Invoice(StripeInvoiceWebhookEvent {
            event_id: "evt_3".to_owned(),
            kind: InvoiceEventType::Paid,
            invoice: StripeInvoiceReference {
                stripe_subscription_id: Some("sub_3".to_owned()),
            },
        })
    );
}

#[tokio::test]
async fn records_an_unmodeled_event_type_as_unknown_so_the_delivery_is_still_acked() {
    let event = verify(serde_json::json!({
        "id": "evt_4",
        "type": "customer.created",
        "data": { "object": { "id": "cus_1" } },
    }))
    .await;

    assert_eq!(
        event,
        StripeWebhookEvent::Unknown(StripeUnknownWebhookEvent {
            event_id: "evt_4".to_owned(),
            kind: UnknownEventType::Unknown,
        })
    );
}

#[test]
fn accepts_stripes_reference_signature_within_the_tolerance() {
    assert_eq!(
        verify_signature(
            VECTOR_PAYLOAD,
            VECTOR_HEADER,
            VECTOR_SECRET,
            at(SIGNED_AT + 100)
        ),
        Ok(())
    );
}

#[test]
fn accepts_the_header_when_any_one_v1_signature_matches() {
    let header = format!("t={SIGNED_AT},v1=deadbeef,v0=ignored,v1={VECTOR_SIGNATURE}");

    assert_eq!(
        verify_signature(VECTOR_PAYLOAD, &header, VECTOR_SECRET, at(SIGNED_AT)),
        Ok(())
    );
}

#[test]
fn rejects_stripes_reference_signature_once_older_than_300_seconds() {
    assert_eq!(
        verify_signature(
            VECTOR_PAYLOAD,
            VECTOR_HEADER,
            VECTOR_SECRET,
            at(SIGNED_AT + 301)
        ),
        Err("Timestamp outside the tolerance zone".to_owned())
    );
}

#[test]
fn rejects_a_tampered_payload_or_another_secret() {
    let mismatch =
        Err("No signatures found matching the expected signature for payload.".to_owned());

    assert_eq!(
        verify_signature(
            &VECTOR_PAYLOAD.replace("evt_test_webhook", "evt_forged"),
            VECTOR_HEADER,
            VECTOR_SECRET,
            at(SIGNED_AT)
        ),
        mismatch
    );
    assert_eq!(
        verify_signature(VECTOR_PAYLOAD, VECTOR_HEADER, "whsec_other", at(SIGNED_AT)),
        mismatch
    );
}

#[test]
fn rejects_a_header_without_a_timestamp_or_a_v1_signature() {
    assert_eq!(
        verify_signature(
            VECTOR_PAYLOAD,
            &format!("v1={VECTOR_SIGNATURE}"),
            VECTOR_SECRET,
            at(SIGNED_AT)
        ),
        Err("Unable to extract timestamp and signatures from header".to_owned())
    );
    assert_eq!(
        verify_signature(
            VECTOR_PAYLOAD,
            &format!("t={SIGNED_AT},v0={VECTOR_SIGNATURE}"),
            VECTOR_SECRET,
            at(SIGNED_AT)
        ),
        Err("No signatures found with expected scheme".to_owned())
    );
}

/// One request as the mock Stripe received it.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Received {
    method: String,
    path: String,
    authorization: Option<String>,
    content_type: Option<String>,
    idempotency_key: bool,
    body: String,
}

fn parse_request(raw: &str) -> Received {
    let (head, body) = raw.split_once("\r\n\r\n").unwrap();
    let mut lines = head.lines();
    let mut request_line = lines.next().unwrap().split(' ');
    let method = request_line.next().unwrap().to_owned();
    let path = request_line.next().unwrap().to_owned();
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_ascii_lowercase(), value.trim().to_owned()))
        .collect();
    let header = |name: &str| {
        headers
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.clone())
    };
    Received {
        method,
        path,
        authorization: header("authorization"),
        content_type: header("content-type"),
        idempotency_key: header("idempotency-key").is_some(),
        body: body.to_owned(),
    }
}

fn content_length(head: &str) -> usize {
    head.lines()
        .filter_map(|line| line.split_once(':'))
        .find(|(name, _)| name.trim().eq_ignore_ascii_case("content-length"))
        .map_or(0, |(_, value)| value.trim().parse().unwrap())
}

/// Reads one HTTP/1.1 request off the socket: the head, then as many body bytes as it declares.
async fn read_request(socket: &mut TcpStream) -> String {
    let mut buffer = Vec::new();
    let mut chunk = [0_u8; 4096];
    loop {
        let read = socket.read(&mut chunk).await.unwrap();
        buffer.extend_from_slice(&chunk[..read]);
        let text = String::from_utf8_lossy(&buffer).into_owned();
        if let Some((head, body)) = text.split_once("\r\n\r\n")
            && body.len() >= content_length(head)
        {
            return text;
        }
        if read == 0 {
            return text;
        }
    }
}

/// A local server standing in for api.stripe.com: records each request and answers every one
/// with `status` and the JSON `response`.
async fn mock_stripe(
    status: u16,
    response: serde_json::Value,
) -> (String, Arc<Mutex<Vec<Received>>>) {
    let received = Arc::new(Mutex::new(Vec::new()));
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let recorded = Arc::clone(&received);
    tokio::spawn(async move {
        loop {
            let (mut socket, _) = listener.accept().await.unwrap();
            let request = read_request(&mut socket).await;
            recorded.lock().unwrap().push(parse_request(&request));
            let body = response.to_string();
            let reply = format!(
                "HTTP/1.1 {status} Mock\r\nContent-Type: application/json\r\n\
                 Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            socket.write_all(reply.as_bytes()).await.unwrap();
            socket.shutdown().await.unwrap();
        }
    });
    (format!("http://{address}"), received)
}

const ORG: OrganizationId =
    OrganizationId::new(Uuid::from_u128(0x1111_1111_1111_1111_1111_1111_1111_1111));

#[tokio::test]
async fn creates_a_customer_tagged_with_the_organization_as_a_form_encoded_bearer_request() {
    let (base, received) = mock_stripe(200, serde_json::json!({ "id": "cus_123" })).await;

    let customer = gateway(&base)
        .create_customer(CreateCustomerInput {
            organization_id: ORG,
            email: Some("billing+acme@example.com".to_owned()),
        })
        .await
        .unwrap();

    assert_eq!(customer.stripe_customer_id, "cus_123");
    assert_eq!(
        *received.lock().unwrap(),
        vec![Received {
            method: "POST".to_owned(),
            path: "/v1/customers".to_owned(),
            authorization: Some("Bearer sk_test".to_owned()),
            content_type: Some("application/x-www-form-urlencoded".to_owned()),
            idempotency_key: true,
            body: "metadata[organization_id]=11111111-1111-1111-1111-111111111111\
                   &email=billing%2Bacme%40example.com"
                .to_owned(),
        }]
    );
}

#[tokio::test]
async fn creates_a_subscription_on_the_default_price_and_reads_its_state() {
    let (base, received) = mock_stripe(
        200,
        serde_json::json!({
            "id": "sub_123",
            "status": "incomplete",
            "items": { "data": [{ "current_period_end": 1_800_000_000 }] },
        }),
    )
    .await;

    let state = gateway(&base)
        .create_subscription(CreateSubscriptionInput {
            stripe_customer_id: "cus_123".to_owned(),
        })
        .await
        .unwrap();

    assert_eq!(
        state,
        SubscriptionState {
            stripe_subscription_id: "sub_123".to_owned(),
            status: "incomplete".to_owned(),
            current_period_end: Some(at(1_800_000_000)),
        }
    );
    let received = received.lock().unwrap();
    assert_eq!(
        (
            received[0].method.as_str(),
            received[0].path.as_str(),
            received[0].body.as_str()
        ),
        (
            "POST",
            "/v1/subscriptions",
            "customer=cus_123&items[0][price]=price_test"
        )
    );
}

#[tokio::test]
async fn cancels_a_subscription_with_a_delete_and_no_body() {
    let (base, received) = mock_stripe(
        200,
        serde_json::json!({ "id": "sub_123", "status": "canceled", "current_period_end": 1_700_000_000 }),
    )
    .await;

    let result = gateway(&base)
        .cancel_subscription(CancelSubscriptionInput {
            stripe_subscription_id: "sub_123".to_owned(),
        })
        .await
        .unwrap();

    assert_eq!(
        result,
        CancelSubscriptionResult {
            status: "canceled".to_owned(),
            current_period_end: Some(at(1_700_000_000)),
        }
    );
    let received = received.lock().unwrap();
    assert_eq!(
        (
            received[0].method.as_str(),
            received[0].path.as_str(),
            received[0].body.as_str(),
            received[0].idempotency_key
        ),
        ("DELETE", "/v1/subscriptions/sub_123", "", false)
    );
}

#[tokio::test]
async fn a_stripe_error_response_is_billing_gateway_unavailable_carrying_stripes_message() {
    let (base, _) = mock_stripe(
        402,
        serde_json::json!({ "error": { "type": "card_error", "message": "Your card was declined." } }),
    )
    .await;

    let error = gateway(&base)
        .create_subscription(CreateSubscriptionInput {
            stripe_customer_id: "cus_123".to_owned(),
        })
        .await
        .unwrap_err();

    assert_eq!(
        error,
        BillingGatewayUnavailable {
            message: "Stripe subscription create failed: Your card was declined. \
                      (HTTP 402 Payment Required)"
                .to_owned()
        }
    );
}

#[tokio::test]
async fn an_unreachable_stripe_is_billing_gateway_unavailable() {
    let error = gateway(STRIPE_UNUSED)
        .cancel_subscription(CancelSubscriptionInput {
            stripe_subscription_id: "sub_123".to_owned(),
        })
        .await
        .unwrap_err();

    assert!(
        error
            .message
            .starts_with("Stripe subscription cancel failed: ")
    );
}
