use std::sync::Arc;

use billing_application::queries::find_subscription_by_organization::handler::find_subscription_by_organization_handler;
use billing_application::queries::find_subscription_by_organization::query::FindSubscriptionByOrganizationQuery;
use billing_application::queries::{BillingQueryGroup, BillingQueryHandlers};
use cqrs::{Dispatcher, DispatcherOptions, SpanAttributes, handler, handlers_of};
use database::Database;

fn span_attributes() -> SpanAttributes<BillingQueryGroup> {
    SpanAttributes::new().with(|query: &FindSubscriptionByOrganizationQuery| {
        vec![("organization.id", query.organization_id.to_string().into())]
    })
}

pub struct BillingQueryDependencies {
    pub database: Database,
}

/// This module's slice of the read-side dispatch surface.
pub fn billing_queries(dependencies: BillingQueryDependencies) -> Dispatcher<BillingQueryGroup> {
    let deps = Arc::new(dependencies);
    Dispatcher::new(
        handlers_of(BillingQueryHandlers {
            find_subscription_by_organization: handler(
                move |query: FindSubscriptionByOrganizationQuery| {
                    let deps = Arc::clone(&deps);
                    async move { find_subscription_by_organization_handler(&deps.database, query).await }
                },
            ),
        }),
        DispatcherOptions::new().span_attributes(span_attributes()),
    )
}
