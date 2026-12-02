use std::sync::Arc;

use axum::Router;
use axum::extract::FromRef;
use cqrs::{CommandBus, QueryBus};
use kernel::ports::HasPermissions;
use platform_infra::auth::Authenticator;
use platform_infra::http::{UnknownEndpoint, endpoint, route};

use super::cancel_subscription::endpoint::cancel_subscription_endpoint;
use super::get_current_subscription::endpoint::get_current_subscription_endpoint;
use super::start_subscription::endpoint::start_subscription_endpoint;
use super::stripe_webhook::endpoint::stripe_webhook_endpoint;

/// The authenticated `billing` group and the public `billingWebhooks` group.
pub fn billing_routes<S>(router: Router<S>) -> Result<Router<S>, UnknownEndpoint>
where
    S: Clone + Send + Sync + 'static,
    CommandBus: FromRef<S>,
    QueryBus: FromRef<S>,
    HasPermissions: FromRef<S>,
    Arc<dyn Authenticator>: FromRef<S>,
{
    let group = "billing";
    let router = route(
        router,
        endpoint(group, "startSubscription")?,
        "BillingLive.startSubscription",
        start_subscription_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "getCurrentSubscription")?,
        "BillingLive.getCurrentSubscription",
        get_current_subscription_endpoint,
    );
    let router = route(
        router,
        endpoint(group, "cancelSubscription")?,
        "BillingLive.cancelSubscription",
        cancel_subscription_endpoint,
    );
    Ok(route(
        router,
        endpoint("billingWebhooks", "handleStripeWebhook")?,
        "BillingLive.stripeWebhook",
        stripe_webhook_endpoint,
    ))
}
