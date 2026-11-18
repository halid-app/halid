//! Calendar dates for shot and scan dates (FR-LIB-05), stored as
//! `YYYY-MM-DD`.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// A valid proleptic Gregorian date. Orders chronologically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(type = "string", rename = "IsoDate")
)]
pub struct Date {
    year: u16,
    month: u8,
    day: u8,
}

impl Date {
    /// `None` unless `year`-`month`-`day` is a real day (years 1–9999).
    pub fn new(year: u16, month: u8, day: u8) -> Option<Self> {
        let valid = (1..=9999).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        valid.then_some(Self { year, month, day })
    }

    pub fn year(self) -> u16 {
        self.year
    }

    pub fn month(self) -> u8 {
        self.month
    }

    pub fn day(self) -> u8 {
        self.day
    }

    /// The day `days` after 1 January 1970, in the proleptic Gregorian
    /// calendar (Howard Hinnant's `civil_from_days`). `None` outside years
    /// 1–9999.
    pub fn from_unix_days(days: i64) -> Option<Self> {
        let z = days + 719_468;
        let era = z.div_euclid(146_097);
        let doe = z.rem_euclid(146_097);
        let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = if mp < 10 { mp + 3 } else { mp - 9 };
        let y = yoe + era * 400 + i64::from(m <= 2);
        Date::new(u16::try_from(y).ok()?, m as u8, d as u8)
    }
}

fn days_in_month(year: u16, month: u8) -> u8 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if (year.is_multiple_of(4) && !year.is_multiple_of(100)) || year.is_multiple_of(400) => {
            29
        }
        2 => 28,
        _ => 0,
    }
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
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
        let err = || DateError(s.to_owned());
        let b = s.as_bytes();
        if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
            return Err(err());
        }
        let num = |r: std::ops::Range<usize>| {
            s.get(r)
                .filter(|t| t.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|t| t.parse::<u16>().ok())
        };
        let (year, month, day) = (
            num(0..4).ok_or_else(err)?,
            num(5..7).ok_or_else(err)?,
            num(8..10).ok_or_else(err)?,
        );
        Date::new(year, month as u8, day as u8).ok_or_else(err)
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

/// A local date and time to the second, as cameras record capture times
/// (EXIF `DateTimeOriginal` has no time zone). Stored as
/// `YYYY-MM-DDTHH:MM:SS`; orders chronologically.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[cfg_attr(
    feature = "ts",
    derive(ts_rs::TS),
    ts(type = "string", rename = "IsoDateTime")
)]
pub struct DateTime {
    date: Date,
    hour: u8,
    minute: u8,
    second: u8,
}

impl DateTime {
    /// `None` unless the time is a real one (seconds 0–59).
    pub fn new(date: Date, hour: u8, minute: u8, second: u8) -> Option<Self> {
        (hour < 24 && minute < 60 && second < 60).then_some(Self {
            date,
            hour,
            minute,
            second,
        })
    }

    pub fn date(self) -> Date {
        self.date
    }

    pub fn hour(self) -> u8 {
        self.hour
    }

    pub fn minute(self) -> u8 {
        self.minute
    }

    pub fn second(self) -> u8 {
        self.second
    }

    /// An EXIF date and time, `YYYY:MM:DD HH:MM:SS`. `None` for anything
    /// else, such as the blanks a camera writes when its clock isn't set.
    pub fn from_exif(s: &str) -> Option<Self> {
        let s = s.trim_matches(|c: char| c == '\0' || c.is_whitespace());
        let (date, time) = s.split_once(' ')?;
        let date = date.split(':').collect::<Vec<_>>();
        let [y, m, d] = date.as_slice() else {
            return None;
        };
        format!("{y}-{m}-{d}T{time}").parse().ok()
    }

    /// As EXIF writes it, `YYYY:MM:DD HH:MM:SS`.
    pub fn to_exif(self) -> String {
        let d = self.date;
        format!(
            "{:04}:{:02}:{:02} {:02}:{:02}:{:02}",
            d.year(),
            d.month(),
            d.day(),
            self.hour,
            self.minute,
            self.second
        )
    }
}

impl fmt::Display for DateTime {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{}T{:02}:{:02}:{:02}",
            self.date, self.hour, self.minute, self.second
        )
    }
}

impl FromStr for DateTime {
    type Err = DateError;

    fn from_str(s: &str) -> Result<Self, DateError> {
        let err = || DateError(s.to_owned());
        let (date, time) = s.split_once('T').ok_or_else(err)?;
        let t = time.as_bytes();
        if t.len() != 8 || t[2] != b':' || t[5] != b':' {
            return Err(err());
        }
        let num = |r: std::ops::Range<usize>| {
            time.get(r)
                .filter(|x| x.bytes().all(|c| c.is_ascii_digit()))
                .and_then(|x| x.parse::<u8>().ok())
        };
        let (hour, minute, second) = (
            num(0..2).ok_or_else(err)?,
            num(3..5).ok_or_else(err)?,
            num(6..8).ok_or_else(err)?,
        );
        DateTime::new(date.parse().map_err(|_| err())?, hour, minute, second).ok_or_else(err)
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
