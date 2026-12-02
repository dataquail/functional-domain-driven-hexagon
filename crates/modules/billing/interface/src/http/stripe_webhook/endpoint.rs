use axum::body::Bytes;
use axum::extract::State;
use axum::extract::rejection::BytesRejection;
use axum::http::HeaderMap;
use billing_application::commands::ingest_stripe_webhook::command::{
    IngestStripeWebhookCommand, IngestStripeWebhookError,
};
use contracts::http_errors::{BadRequest, Unauthorized};
use cqrs::CommandBus;
use platform_infra::http::{EmptyBody, HttpFailure, recover_persistence_unavailable};

const STRIPE_SIGNATURE: &str = "stripe-signature";

fn to_http(error: IngestStripeWebhookError) -> HttpFailure {
    match error {
        IngestStripeWebhookError::InvalidWebhookSignature(invalid) => {
            HttpFailure::declared(&Unauthorized::with_message(invalid.message))
        }
        IngestStripeWebhookError::PersistenceUnavailable(down) => {
            HttpFailure::declared(&recover_persistence_unavailable(down))
        }
    }
}

fn read_body(body: Result<Bytes, BytesRejection>) -> Result<String, HttpFailure> {
    let failed = |cause: String| {
        HttpFailure::declared(&BadRequest::with_message(format!(
            "Failed to read body: {cause}"
        )))
    };
    let bytes = body.map_err(|rejection| failed(rejection.body_text()))?;
    String::from_utf8(bytes.to_vec()).map_err(|error| failed(error.to_string()))
}

/// Public: Stripe carries no session, so the signature is the authentication, checked by the
/// command over the exact bytes Stripe signed — which is why the body is read raw, never decoded.
pub async fn stripe_webhook_endpoint(
    State(command_bus): State<CommandBus>,
    headers: HeaderMap,
    body: Result<Bytes, BytesRejection>,
) -> Result<EmptyBody, HttpFailure> {
    let signature = headers
        .get(STRIPE_SIGNATURE)
        .and_then(|value| value.to_str().ok())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| {
            HttpFailure::declared(&Unauthorized::with_message(
                "Missing stripe-signature header",
            ))
        })?
        .to_owned();
    let payload = read_body(body)?;
    command_bus
        .execute(IngestStripeWebhookCommand { payload, signature })
        .await
        .map_err(|failure| HttpFailure::from_failure(failure, to_http))?;
    Ok(EmptyBody)
}
