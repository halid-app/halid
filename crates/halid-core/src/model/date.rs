use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};
use time::format_description::BorrowedFormatItem;
use time::macros::format_description;
use time::{Month, OffsetDateTime, PrimitiveDateTime, Time};

const DATE: &[BorrowedFormatItem<'_>] = format_description!("[year]-[month]-[day]");
const DATE_TIME: &[BorrowedFormatItem<'_>] =
    format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]");
const EXIF: &[BorrowedFormatItem<'_>] =
    format_description!("[year]:[month]:[day] [hour]:[minute]:[second]");
const MONTH_AND_YEAR: &[BorrowedFormatItem<'_>] = format_description!("[month repr:short] [year]");

/// A valid proleptic Gregorian date, stored as `YYYY-MM-DD`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(type = "string", rename = "IsoDate")
)]
pub struct Date(time::Date);

impl Date {
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let month = Month::try_from(month).ok()?;
        time::Date::from_calendar_date(year.into(), month, day)
            .ok()
            .and_then(Self::checked)
    }

    fn checked(d: time::Date) -> Option<Self> {
        (1..=9999).contains(&d.year()).then_some(Self(d))
    }

    pub fn year(self) -> u16 {
        self.0.year() as u16
    }

    pub fn month(self) -> u8 {
        self.0.month().into()
    }

    pub fn day(self) -> u8 {
        self.0.day()
    }

    pub fn from_unix_days(days: i64) -> Option<Self> {
        let t = OffsetDateTime::from_unix_timestamp(days.checked_mul(86_400)?).ok()?;
        Self::checked(t.date())
    }

    /// "Aug 2026", in English whatever the system's language.
    pub fn month_and_year(self) -> String {
        written(self.0.format(MONTH_AND_YEAR))
    }
}

// time reads a sign before the year; Halid never writes one.
fn unsigned(s: &str) -> Option<&str> {
    s.starts_with(|c: char| c.is_ascii_digit()).then_some(s)
}

// Can't fail: each format asks only for fields its type has, and years have four digits.
fn written(s: Result<String, time::error::Format>) -> String {
    s.expect("a format its type can fill")
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&written(self.0.format(DATE)))
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct DateError(String);

impl fmt::Display for DateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "'{}' is not a date (expected YYYY-MM-DD)", self.0)
    }
}

impl std::error::Error for DateError {}

impl FromStr for Date {
    type Err = DateError;

    fn from_str(s: &str) -> Result<Self, DateError> {
        unsigned(s)
            .and_then(|s| time::Date::parse(s, DATE).ok())
            .and_then(Self::checked)
            .ok_or_else(|| DateError(s.to_owned()))
    }
}

impl Serialize for Date {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for Date {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

/// Local time, as cameras record it (EXIF has no time zone); stored as `YYYY-MM-DDTHH:MM:SS`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(type = "string", rename = "IsoDateTime")
)]
pub struct DateTime(PrimitiveDateTime);

impl DateTime {
    pub fn new(date: Date, hour: u8, minute: u8, second: u8) -> Option<Self> {
        let time = Time::from_hms(hour, minute, second).ok()?;
        Some(Self(PrimitiveDateTime::new(date.0, time)))
    }

    fn parse(s: &str, format: &[BorrowedFormatItem<'_>]) -> Option<Self> {
        let t = PrimitiveDateTime::parse(unsigned(s)?, format).ok()?;
        Date::checked(t.date()).map(|_| Self(t))
    }

    pub fn date(self) -> Date {
        Date(self.0.date())
    }

    pub fn hour(self) -> u8 {
        self.0.hour()
    }

    pub fn minute(self) -> u8 {
        self.0.minute()
    }

    pub fn second(self) -> u8 {
        self.0.second()
    }

    /// `None` for anything else, such as the blanks a camera writes when its clock isn't set.
    pub fn from_exif(s: &str) -> Option<Self> {
        Self::parse(
            s.trim_matches(|c: char| c == '\0' || c.is_whitespace()),
            EXIF,
        )
    }

    pub fn to_exif(self) -> String {
        written(self.0.format(EXIF))
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&written(self.0.format(DATE_TIME)))
    }
}

impl FromStr for DateTime {
    type Err = DateError;

    fn from_str(s: &str) -> Result<Self, DateError> {
        Self::parse(s, DATE_TIME).ok_or_else(|| DateError(s.to_owned()))
    }
}

impl Serialize for DateTime {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for DateTime {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        s.parse().map_err(serde::de::Error::custom)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_and_prints_date_times() {
        let t: DateTime = "2026-09-22T14:02:31".parse().unwrap();
        assert_eq!(
            (t.date().to_string(), t.hour(), t.minute(), t.second()),
            ("2026-09-22".to_owned(), 14, 2, 31)
        );
        assert_eq!(
            serde_json::to_string(&t).unwrap(),
            "\"2026-09-22T14:02:31\""
        );
        assert!(t < "2026-09-22T15:40:00".parse().unwrap());
        for bad in [
            "2026-09-22",
            "2026-09-22T24:00:00",
            "2026-09-22T14:60:00",
            "2026-09-22T14:02:60",
            "2026-09-22T4:02:31",
            "+2026-09-22T14:02:31",
            "2026-09-22T14:02",
            "2026-02-30T10:00:00",
            "2026-09-22 14:02:31",
        ] {
            assert!(bad.parse::<DateTime>().is_err(), "{bad}");
        }
    }

    #[test]
    fn reads_exif_capture_times() {
        assert_eq!(
            DateTime::from_exif("2026:09:22 14:02:31\0"),
            "2026-09-22T14:02:31".parse().ok()
        );
        let t: DateTime = "2026-09-02T04:02:01".parse().unwrap();
        assert_eq!(t.to_exif(), "2026:09:02 04:02:01");
        assert_eq!(DateTime::from_exif(&t.to_exif()), Some(t));
        for bad in [
            "    :  :     :  :  ",
            "0000:00:00 00:00:00",
            "2026:09:22",
            "2026:9:22 14:02:31",
            "2026:09:22 14:02:60",
            "2026-09-22 14:02:31",
            "",
        ] {
            assert_eq!(DateTime::from_exif(bad), None, "{bad}");
        }
    }

    #[test]
    fn parses_and_prints_iso_dates() {
        let d: Date = "2026-08-12".parse().unwrap();
        assert_eq!((d.year(), d.month(), d.day()), (2026, 8, 12));
        assert_eq!(d.to_string(), "2026-08-12");
        assert_eq!(serde_json::to_string(&d).unwrap(), "\"2026-08-12\"");
        assert_eq!(
            serde_json::from_str::<Date>("\"2024-02-29\"").unwrap(),
            Date::new(2024, 2, 29).unwrap()
        );
    }

    #[test]
    fn rejects_what_is_not_a_day() {
        for bad in [
            "2026-02-29",
            "2026-13-01",
            "2026-04-31",
            "2026-8-12",
            "26-08-12",
            "+2026-08-12",
            "2026-08-1x",
            "0000-01-01",
            "",
        ] {
            assert!(bad.parse::<Date>().is_err(), "{bad}");
        }
        assert!(
            serde_json::from_str::<Date>("\"1900-02-29\"").is_err(),
            "1900 is not a leap year"
        );
        assert!("2000-02-29".parse::<Date>().is_ok(), "2000 is");
    }

    #[test]
    fn days_count_from_1970() {
        assert_eq!(Date::from_unix_days(0), Date::new(1970, 1, 1));
        assert_eq!(Date::from_unix_days(20_601), Date::new(2026, 5, 28));
        assert_eq!(Date::from_unix_days(20_601 - 28), Date::new(2026, 4, 30));
        assert_eq!(
            Date::from_unix_days(11_016),
            Date::new(2000, 2, 29),
            "a leap day"
        );
        assert_eq!(
            (
                Date::from_unix_days(-719_162),
                Date::from_unix_days(2_932_896)
            ),
            (Date::new(1, 1, 1), Date::new(9999, 12, 31))
        );
        assert_eq!(
            (
                Date::from_unix_days(-719_163),
                Date::from_unix_days(2_932_897)
            ),
            (None, None),
            "years 1–9999 only"
        );
    }

    #[test]
    fn orders_chronologically() {
        let a: Date = "2026-08-19".parse().unwrap();
        let b: Date = "2026-09-02".parse().unwrap();
        assert!(a < b);
    }
}
