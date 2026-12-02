use kernel::ports::Clock;
use time::{Duration, OffsetDateTime};

use crate::runtime::SystemClock;

#[test]
fn reads_the_current_instant_in_utc() {
    let before = OffsetDateTime::now_utc();
    let now = SystemClock.now();
    let after = OffsetDateTime::now_utc();

    assert!(before <= now && now <= after);
    assert!(now.offset().is_utc());
    assert!(after - before < Duration::seconds(5));
}
