use kernel::ddd::{Criteria, Scalar};
use pretty_assertions::assert_eq;
use time::macros::datetime;

use super::specification::with_stripe_event_id;
use super::webhook_event_record_value_object::WebhookEventRecord;

fn record() -> WebhookEventRecord {
    WebhookEventRecord {
        stripe_event_id: "evt_abc".to_owned(),
        received_at: datetime!(2025-01-01 00:00 UTC),
    }
}

#[test]
fn matches_the_record_with_the_given_stripe_event_id_and_no_other() {
    assert!(with_stripe_event_id("evt_abc").is_satisfied_by(&record()));
    assert!(!with_stripe_event_id("evt_other").is_satisfied_by(&record()));
}

#[test]
fn carries_an_eq_criteria_over_the_stripe_event_id_column() {
    assert_eq!(
        with_stripe_event_id("evt_abc").criteria(),
        &Criteria::Eq {
            field: "stripeEventId",
            value: Scalar::Text("evt_abc".to_owned())
        }
    );
}
