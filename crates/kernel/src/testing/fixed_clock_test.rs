use pretty_assertions::assert_eq;
use time::{Duration, OffsetDateTime};

use crate::ports::Clock;
use crate::testing::FixedClock;

#[test]
fn starts_at_the_epoch_and_moves_only_when_told() {
    let clock = FixedClock::new();
    assert_eq!(clock.now(), OffsetDateTime::UNIX_EPOCH);
    clock.advance(Duration::seconds(90));
    assert_eq!(
        clock.now(),
        OffsetDateTime::UNIX_EPOCH + Duration::seconds(90)
    );
}
