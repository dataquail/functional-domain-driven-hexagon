use std::sync::Arc;

use async_trait::async_trait;
use billing_domain::ports::clients::billing_gateway_client::{
    BillingGateway, CancelSubscriptionInput, CancelSubscriptionResult, CreateCustomerInput,
    CreateCustomerResult, CreateSubscriptionInput, SubscriptionState, VerifyWebhookInput,
};
use billing_domain::subscription::errors::{BillingGatewayUnavailable, InvalidWebhookSignature};
use billing_domain::webhook_event::stripe_webhook_value_object::{
    InvoiceEventType, StripeInvoiceReference, StripeInvoiceWebhookEvent,
    StripeSubscriptionSnapshot, StripeSubscriptionWebhookEvent, StripeUnknownWebhookEvent,
    StripeWebhookEvent, SubscriptionEventType, UnknownEventType,
};
use hmac::{Hmac, KeyInit, Mac};
use http::{Method, Request, StatusCode, header};
use kernel::ports::{Clock, Crypto};
use platform_infra::runtime::HttpClient;
use serde_json::Value;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use time::OffsetDateTime;

pub const STRIPE_API_BASE: &str = "https://api.stripe.com";

/// Stripe's own default tolerance for a signature's timestamp, in seconds.
pub const SIGNATURE_TOLERANCE_SECONDS: i64 = 300;

const SIGNATURE_SCHEME: &str = "v1";

/// What the gateway reads from configuration. No API version is pinned: Stripe answers with
/// the account's default, as the TS SDK did with its own.
#[derive(Clone)]
pub struct StripeSettings {
    pub secret_key: String,
    pub webhook_secret: String,
    pub price_id_default: String,
    pub api_base: String,
}

impl StripeSettings {
    pub fn new(
        secret_key: impl Into<String>,
        webhook_secret: impl Into<String>,
        price_id_default: impl Into<String>,
    ) -> Self {
        Self {
            secret_key: secret_key.into(),
            webhook_secret: webhook_secret.into(),
            price_id_default: price_id_default.into(),
            api_base: STRIPE_API_BASE.to_owned(),
        }
    }

    pub fn with_api_base(mut self, api_base: impl Into<String>) -> Self {
        self.api_base = api_base.into();
        self
    }
}

/// `BillingGateway` over Stripe's REST API: form-encoded requests with the secret key as a
/// bearer token, and webhook signatures verified locally.
pub struct BillingGatewayLive {
    http: Arc<dyn HttpClient>,
    settings: StripeSettings,
    clock: Arc<dyn Clock>,
    crypto: Arc<dyn Crypto>,
}

impl BillingGatewayLive {
    pub fn new(
        http: Arc<dyn HttpClient>,
        settings: StripeSettings,
        clock: Arc<dyn Clock>,
        crypto: Arc<dyn Crypto>,
    ) -> Self {
        Self {
            http,
            settings,
            clock,
            crypto,
        }
    }

    async fn send(
        &self,
        method: Method,
        path: &str,
        form: &[(&str, &str)],
    ) -> Result<Value, String> {
        let mut request = Request::builder()
            .method(method.clone())
            .uri(format!("{}{path}", self.settings.api_base))
            .header(
                header::AUTHORIZATION,
                format!("Bearer {}", self.settings.secret_key),
            )
            .header(header::ACCEPT, "application/json")
            .header(header::CONTENT_TYPE, "application/x-www-form-urlencoded");
        let mut body = Vec::new();
        if method == Method::POST {
            request = request.header(
                "Idempotency-Key",
                format!("stripe-retry-{}", self.crypto.random_uuid_v4()),
            );
            body = form_encode(form).into_bytes();
        }
        let request = request.body(body).map_err(|error| error.to_string())?;
        let response = self
            .http
            .fetch(request)
            .await
            .map_err(|error| error.to_string())?;
        let status = response.status();
        let json: Value = serde_json::from_slice(response.body())
            .map_err(|error| format!("unreadable response ({status}): {error}"))?;
        if status.is_success() {
            Ok(json)
        } else {
            Err(stripe_error_message(status, &json))
        }
    }
}

fn stripe_error_message(status: StatusCode, body: &Value) -> String {
    body.pointer("/error/message")
        .and_then(Value::as_str)
        .map_or_else(
            || format!("HTTP {status}"),
            |message| format!("{message} (HTTP {status})"),
        )
}

/// Encodes as the Stripe SDK does: `encodeURIComponent` plus `!*()'`, brackets left readable.
fn form_encode(fields: &[(&str, &str)]) -> String {
    fields
        .iter()
        .map(|(key, value)| format!("{}={}", encode_component(key), encode_component(value)))
        .collect::<Vec<_>>()
        .join("&")
}

fn encode_component(raw: &str) -> String {
    raw.bytes()
        .map(|byte| match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' | b'[' | b']' => {
                char::from(byte).to_string()
            }
            other => format!("%{other:02X}"),
        })
        .collect()
}

fn epoch(value: Option<&Value>) -> Option<OffsetDateTime> {
    value
        .and_then(Value::as_i64)
        .and_then(|seconds| OffsetDateTime::from_unix_timestamp(seconds).ok())
}

/// The period end lives on the subscription for older API versions and on each item for newer
/// ones: the parent first, then the first item.
fn period_end(subscription: &Value) -> Option<OffsetDateTime> {
    epoch(subscription.get("current_period_end"))
        .or_else(|| epoch(subscription.pointer("/items/data/0/current_period_end")))
}

fn subscription_state(subscription: &Value) -> Result<SubscriptionState, String> {
    let field = |name: &str| {
        subscription
            .get(name)
            .and_then(Value::as_str)
            .map(str::to_owned)
            .ok_or_else(|| format!("the subscription carries no {name}"))
    };
    Ok(SubscriptionState {
        stripe_subscription_id: field("id")?,
        status: field("status")?,
        current_period_end: period_end(subscription),
    })
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// `t=<unix seconds>,v1=<hex HMAC-SHA256 of "t.payload">` — any number of `v1` entries, one of
/// which must match, and a timestamp no older than the tolerance.
pub(super) fn verify_signature(
    payload: &str,
    header: &str,
    secret: &str,
    now: OffsetDateTime,
) -> Result<(), String> {
    if payload.is_empty() {
        return Err("No webhook payload was provided.".to_owned());
    }
    if header.is_empty() {
        return Err("No stripe-signature header value was provided.".to_owned());
    }
    let mut timestamp: Option<i64> = None;
    let mut signatures: Vec<&str> = Vec::new();
    for item in header.split(',') {
        let mut parts = item.splitn(2, '=');
        match (parts.next(), parts.next()) {
            (Some("t"), Some(value)) => timestamp = value.parse().ok(),
            (Some(SIGNATURE_SCHEME), Some(value)) => signatures.push(value),
            _ => {}
        }
    }
    let Some(timestamp) = timestamp else {
        return Err("Unable to extract timestamp and signatures from header".to_owned());
    };
    if signatures.is_empty() {
        return Err("No signatures found with expected scheme".to_owned());
    }
    let mut mac = <Hmac<Sha256> as KeyInit>::new_from_slice(secret.as_bytes())
        .map_err(|error| error.to_string())?;
    mac.update(format!("{timestamp}.{payload}").as_bytes());
    let expected = hex(&mac.finalize().into_bytes());
    let matched = signatures.iter().any(|candidate| {
        candidate.len() == expected.len()
            && bool::from(candidate.as_bytes().ct_eq(expected.as_bytes()))
    });
    if !matched {
        return Err("No signatures found matching the expected signature for payload.".to_owned());
    }
    if now.unix_timestamp() - timestamp > SIGNATURE_TOLERANCE_SECONDS {
        return Err("Timestamp outside the tolerance zone".to_owned());
    }
    Ok(())
}

fn subscription_event(
    event_id: String,
    kind: SubscriptionEventType,
    object: &Value,
) -> Result<StripeWebhookEvent, String> {
    let state = subscription_state(object)?;
    Ok(StripeWebhookEvent::Subscription(
        StripeSubscriptionWebhookEvent {
            event_id,
            kind,
            subscription: StripeSubscriptionSnapshot {
                stripe_subscription_id: state.stripe_subscription_id,
                status: state.status,
                current_period_end: state.current_period_end,
            },
        },
    ))
}

/// Stripe's event, reduced to the handful of types billing models; every other type is
/// `unknown`, so the delivery is still acknowledged.
pub(super) fn to_domain_event(event: &Value) -> Result<StripeWebhookEvent, String> {
    let event_id = event
        .get("id")
        .and_then(Value::as_str)
        .ok_or("the event carries no id")?
        .to_owned();
    let object = event.pointer("/data/object").unwrap_or(&Value::Null);
    let invoice = |kind| {
        StripeWebhookEvent::Invoice(StripeInvoiceWebhookEvent {
            event_id: event_id.clone(),
            kind,
            invoice: StripeInvoiceReference {
                stripe_subscription_id: object
                    .get("subscription")
                    .and_then(Value::as_str)
                    .map(str::to_owned),
            },
        })
    };
    match event.get("type").and_then(Value::as_str) {
        Some("customer.subscription.created") => {
            subscription_event(event_id, SubscriptionEventType::Created, object)
        }
        Some("customer.subscription.updated") => {
            subscription_event(event_id, SubscriptionEventType::Updated, object)
        }
        Some("customer.subscription.deleted") => {
            subscription_event(event_id, SubscriptionEventType::Deleted, object)
        }
        Some("invoice.paid") => Ok(invoice(InvoiceEventType::Paid)),
        Some("invoice.payment_failed") => Ok(invoice(InvoiceEventType::PaymentFailed)),
        _ => Ok(StripeWebhookEvent::Unknown(StripeUnknownWebhookEvent {
            event_id,
            kind: UnknownEventType::Unknown,
        })),
    }
}

#[async_trait]
impl BillingGateway for BillingGatewayLive {
    #[tracing::instrument(name = "BillingGateway.createCustomer", skip_all)]
    async fn create_customer(
        &self,
        input: CreateCustomerInput,
    ) -> Result<CreateCustomerResult, BillingGatewayUnavailable> {
        let organization_id = input.organization_id.to_string();
        let mut form = vec![("metadata[organization_id]", organization_id.as_str())];
        if let Some(email) = input.email.as_deref() {
            form.push(("email", email));
        }
        let customer = self
            .send(Method::POST, "/v1/customers", &form)
            .await
            .and_then(|customer| {
                customer
                    .get("id")
                    .and_then(Value::as_str)
                    .map(str::to_owned)
                    .ok_or_else(|| "the customer carries no id".to_owned())
            })
            .map_err(|cause| BillingGatewayUnavailable {
                message: format!("Stripe customer create failed: {cause}"),
            })?;
        Ok(CreateCustomerResult {
            stripe_customer_id: customer,
        })
    }

    #[tracing::instrument(name = "BillingGateway.createSubscription", skip_all)]
    async fn create_subscription(
        &self,
        input: CreateSubscriptionInput,
    ) -> Result<SubscriptionState, BillingGatewayUnavailable> {
        self.send(
            Method::POST,
            "/v1/subscriptions",
            &[
                ("customer", input.stripe_customer_id.as_str()),
                ("items[0][price]", self.settings.price_id_default.as_str()),
            ],
        )
        .await
        .and_then(|subscription| subscription_state(&subscription))
        .map_err(|cause| BillingGatewayUnavailable {
            message: format!("Stripe subscription create failed: {cause}"),
        })
    }

    #[tracing::instrument(name = "BillingGateway.cancelSubscription", skip_all)]
    async fn cancel_subscription(
        &self,
        input: CancelSubscriptionInput,
    ) -> Result<CancelSubscriptionResult, BillingGatewayUnavailable> {
        let path = format!(
            "/v1/subscriptions/{}",
            encode_component(&input.stripe_subscription_id)
        );
        let state = self
            .send(Method::DELETE, &path, &[])
            .await
            .and_then(|subscription| subscription_state(&subscription))
            .map_err(|cause| BillingGatewayUnavailable {
                message: format!("Stripe subscription cancel failed: {cause}"),
            })?;
        Ok(CancelSubscriptionResult {
            status: state.status,
            current_period_end: state.current_period_end,
        })
    }

    #[tracing::instrument(name = "BillingGateway.verifyAndParseWebhook", skip_all)]
    async fn verify_and_parse_webhook(
        &self,
        input: VerifyWebhookInput,
    ) -> Result<StripeWebhookEvent, InvalidWebhookSignature> {
        verify_signature(
            &input.payload,
            &input.signature,
            &self.settings.webhook_secret,
            self.clock.now(),
        )
        .and_then(|()| {
            serde_json::from_str::<Value>(&input.payload).map_err(|error| error.to_string())
        })
        .and_then(|event| to_domain_event(&event))
        .map_err(|cause| InvalidWebhookSignature {
            message: format!("Stripe webhook signature verification failed: {cause}"),
        })
    }
}
