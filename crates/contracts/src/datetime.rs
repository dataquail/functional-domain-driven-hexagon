//! `Schema.DateTimeUtc`: on the wire, exactly `Date.prototype.toISOString()`.

use std::fmt;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::format_description::well_known::Rfc3339;
use time::{OffsetDateTime, UtcOffset};

/// A UTC instant at JavaScript's millisecond precision.
///
/// Encodes as `YYYY-MM-DDTHH:mm:ss.sssZ` — always three fraction digits and `Z`; years outside
/// 0000–9999 as a signed six-digit year (`-000001-…`), as `toISOString` does.
/// Decodes any RFC 3339 timestamp, normalised to UTC and truncated to the millisecond.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct DateTimeUtc(OffsetDateTime);

impl DateTimeUtc {
    pub fn new(instant: OffsetDateTime) -> Self {
        let utc = instant.to_offset(UtcOffset::UTC);
        let truncated = utc.replace_nanosecond(utc.millisecond() as u32 * 1_000_000);
        Self(truncated.unwrap_or(utc))
    }

    pub fn from_unix_millis(millis: i64) -> Option<Self> {
        OffsetDateTime::from_unix_timestamp_nanos(i128::from(millis) * 1_000_000)
            .ok()
            .map(Self)
    }

    pub fn now() -> Self {
        Self::new(OffsetDateTime::now_utc())
    }

    pub fn into_inner(self) -> OffsetDateTime {
        self.0
    }

    pub fn unix_millis(self) -> i64 {
        let millis = self.0.unix_timestamp_nanos() / 1_000_000;
        i64::try_from(millis).unwrap_or(i64::MAX)
    }

    pub fn parse(input: &str) -> Option<Self> {
        OffsetDateTime::parse(input, &Rfc3339).ok().map(Self::new)
    }
}

impl From<OffsetDateTime> for DateTimeUtc {
    fn from(instant: OffsetDateTime) -> Self {
        Self::new(instant)
    }
}

impl fmt::Display for DateTimeUtc {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let year = self.0.year();
        if (0..=9999).contains(&year) {
            write!(f, "{year:04}")?;
        } else {
            let sign = if year < 0 { '-' } else { '+' };
            write!(f, "{sign}{:06}", year.unsigned_abs())?;
        }
        write!(
            f,
            "-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}Z",
            u8::from(self.0.month()),
            self.0.day(),
            self.0.hour(),
            self.0.minute(),
            self.0.second(),
            self.0.millisecond(),
        )
    }
}

impl Serialize for DateTimeUtc {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DateTimeUtc {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = String::deserialize(deserializer)?;
        Self::parse(&raw)
            .ok_or_else(|| serde::de::Error::custom(format!("Expected a DateTimeUtc, got {raw:?}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(millis: i64) -> String {
        DateTimeUtc::from_unix_millis(millis)
            .map(|instant| instant.to_string())
            .unwrap_or_default()
    }

    #[test]
    fn formats_like_to_iso_string() {
        assert_eq!(at(0), "1970-01-01T00:00:00.000Z");
        assert_eq!(at(1_700_000_000_123), "2023-11-14T22:13:20.123Z");
        assert_eq!(at(-1), "1969-12-31T23:59:59.999Z");
        assert_eq!(at(-62_198_755_200_000), "-000001-01-01T00:00:00.000Z");
    }

    #[test]
    fn decodes_offsets_to_utc_and_truncates_to_the_millisecond() {
        let parsed = DateTimeUtc::parse("2024-01-02T03:04:05.006789+02:00").map(|d| d.to_string());
        assert_eq!(parsed.as_deref(), Some("2024-01-02T01:04:05.006Z"));
    }
}
