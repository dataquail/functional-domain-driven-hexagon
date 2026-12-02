use std::sync::{Mutex, PoisonError};

use time::{Duration, OffsetDateTime};

use crate::ports::Clock;

/// A clock that reads what it was set to; starts at the Unix epoch, as Effect's `TestClock`.
pub struct FixedClock {
    now: Mutex<OffsetDateTime>,
}

impl Default for FixedClock {
    fn default() -> Self {
        Self::at(OffsetDateTime::UNIX_EPOCH)
    }
}

impl FixedClock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn at(now: OffsetDateTime) -> Self {
        Self {
            now: Mutex::new(now),
        }
    }

    pub fn set(&self, now: OffsetDateTime) {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner) = now;
    }

    pub fn advance(&self, by: Duration) {
        let mut now = self.now.lock().unwrap_or_else(PoisonError::into_inner);
        *now += by;
    }
}

impl Clock for FixedClock {
    fn now(&self) -> OffsetDateTime {
        *self.now.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
