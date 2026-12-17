use std::fmt;
use std::time::{SystemTime, UNIX_EPOCH};

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Stamp(i64);

const fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month_from_march = (month + 9) % 12;
    let day_of_year = (153 * month_from_march + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

const fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_from_march = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_from_march + 2) / 5 + 1;
    let month = if month_from_march < 10 {
        month_from_march + 3
    } else {
        month_from_march - 9
    };
    let year = year_of_era + era * 400 + if month <= 2 { 1 } else { 0 };
    (year, month, day)
}

const fn days_in_month(year: i64, month: i64) -> i64 {
    match month {
        2 if (year % 4 == 0 && year % 100 != 0) || year % 400 == 0 => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

fn number(text: &str) -> Option<i64> {
    if text.is_empty() || !text.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    text.parse().ok()
}

impl Stamp {
    pub const fn from_unix(seconds: i64) -> Self {
        Self(seconds)
    }

    pub const fn unix(self) -> i64 {
        self.0
    }

    pub fn now() -> Self {
        let seconds = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                i64::try_from(elapsed.as_secs()).unwrap_or(i64::MAX)
            });
        Self(seconds)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let (date, rest) = text.split_once('T')?;
        if date.len() != 10 || rest.len() < 9 {
            return None;
        }
        let (time, zone) = rest.split_at(8);
        let mut parts = date.split('-');
        let year = number(parts.next()?)?;
        let month = number(parts.next()?)?;
        let day = number(parts.next()?)?;
        let mut clock = time.split(':');
        let hour = number(clock.next()?)?;
        let minute = number(clock.next()?)?;
        let second = number(clock.next()?)?;
        if parts.next().is_some() || clock.next().is_some() {
            return None;
        }
        if !(1..=12).contains(&month)
            || !(1..=days_in_month(year, month)).contains(&day)
            || hour > 23
            || minute > 59
            || second > 59
        {
            return None;
        }
        let offset = match zone {
            "Z" => 0,
            _ => {
                let sign = match zone.as_bytes().first() {
                    Some(b'+') => 1,
                    Some(b'-') => -1,
                    _ => return None,
                };
                let digits = zone.get(1..)?.replace(':', "");
                if digits.len() != 4 || zone.len() > 6 {
                    return None;
                }
                let hours = number(digits.get(..2)?)?;
                let minutes = number(digits.get(2..)?)?;
                if hours > 23 || minutes > 59 {
                    return None;
                }
                sign * (hours * 3600 + minutes * 60)
            }
        };
        let days = days_from_civil(year, month, day);
        Some(Self(
            days * 86_400 + hour * 3600 + minute * 60 + second - offset,
        ))
    }
}

impl fmt::Display for Stamp {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let days = self.0.div_euclid(86_400);
        let second_of_day = self.0.rem_euclid(86_400);
        let (year, month, day) = civil_from_days(days);
        write!(
            f,
            "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}Z",
            second_of_day / 3600,
            second_of_day % 3600 / 60,
            second_of_day % 60
        )
    }
}

impl Serialize for Stamp {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Stamp {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let text = String::deserialize(deserializer)?;
        Self::parse(&text).ok_or_else(|| D::Error::custom(format!("data fora do ISO 8601: {text}")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_and_writes_what_the_swift_iso8601_writes() {
        let stamp = Stamp::parse("2026-12-14T20:00:00Z").unwrap();
        assert_eq!(stamp.unix(), 1_797_278_400);
        assert_eq!(stamp.to_string(), "2026-12-14T20:00:00Z");
        assert_eq!(Stamp::from_unix(0).to_string(), "1970-01-01T00:00:00Z");
    }

    #[test]
    fn an_offset_is_read_and_written_back_in_utc() {
        let stamp = Stamp::parse("2026-12-11T10:00:00-03:00").unwrap();
        assert_eq!(stamp, Stamp::parse("2026-12-11T13:00:00Z").unwrap());
        assert_eq!(stamp.to_string(), "2026-12-11T13:00:00Z");
        assert_eq!(
            Stamp::parse("2026-12-11T13:30:00+0130")
                .unwrap()
                .to_string(),
            "2026-12-11T12:00:00Z"
        );
    }

    #[test]
    fn every_day_of_four_centuries_goes_and_comes_back() {
        let start = days_from_civil(1900, 1, 1);
        let end = days_from_civil(2300, 1, 1);
        for days in start..end {
            let (year, month, day) = civil_from_days(days);
            assert!((1..=days_in_month(year, month)).contains(&day));
            assert_eq!(days_from_civil(year, month, day), days);
        }
        assert_eq!(
            Stamp::parse("2024-02-29T23:59:59Z").unwrap().to_string(),
            "2024-02-29T23:59:59Z"
        );
    }

    #[test]
    fn anything_else_is_refused() {
        for bad in [
            "",
            "2026-12-14",
            "2026-12-14 20:00:00Z",
            "2026-12-14T20:00:00",
            "2026-12-14T20:00:00.5Z",
            "2026-13-01T00:00:00Z",
            "2026-02-29T00:00:00Z",
            "2026-12-14T24:00:00Z",
            "2026-12-14T20:60:00Z",
            "2026-12-14T20:00:60Z",
            "2026-12-14T20:00:00+3",
            "2026-12-14T20:00:00+03:00:00",
            "+2026-12-14T20:00:00Z",
            "2026-1-14T20:00:00Z",
        ] {
            assert_eq!(Stamp::parse(bad), None, "{bad}");
        }
    }
}
