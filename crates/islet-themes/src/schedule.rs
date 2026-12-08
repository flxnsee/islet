//! When a theme is in season: a range of days of the year.

use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

/// Days in each month, counting 29 for February so a range can start or
/// end on a leap day.
const DAYS_IN_MONTH: [u8; 12] = [31, 29, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];

/// Days in a year with a leap day.
const YEAR_DAYS: u16 = 366;

/// A day of the year with no year, written `MM-DD` like `12-01`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(try_from = "String", into = "String")]
pub struct MonthDay {
    month: u8,
    day: u8,
}

impl MonthDay {
    /// The day `day` of month `month`, both counted from 1, or `None` if
    /// there is no such day. February 29 counts.
    #[must_use]
    pub fn new(month: u8, day: u8) -> Option<Self> {
        let days = *DAYS_IN_MONTH.get(usize::from(month).checked_sub(1)?)?;
        (1..=days).contains(&day).then_some(Self { month, day })
    }

    #[must_use]
    pub fn month(self) -> u8 {
        self.month
    }

    #[must_use]
    pub fn day(self) -> u8 {
        self.day
    }

    /// The day's place in a year with a leap day, from 0 for January 1
    /// to 365 for December 31.
    fn ordinal(self) -> u16 {
        let before: u16 = DAYS_IN_MONTH[..usize::from(self.month - 1)]
            .iter()
            .map(|&days| u16::from(days))
            .sum();
        before + u16::from(self.day) - 1
    }
}

impl fmt::Display for MonthDay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:02}-{:02}", self.month, self.day)
    }
}

/// Why a day of the year could not be read.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("`{0}` is not a day of the year written as MM-DD, like 12-01")]
pub struct MonthDayError(String);

impl FromStr for MonthDay {
    type Err = MonthDayError;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let error = || MonthDayError(text.to_owned());
        let (month, day) = text.split_once('-').ok_or_else(error)?;
        let two_digits = |part: &str| {
            (part.len() == 2 && part.bytes().all(|b| b.is_ascii_digit()))
                .then(|| part.parse::<u8>().ok())
                .flatten()
        };
        let (Some(month), Some(day)) = (two_digits(month), two_digits(day)) else {
            return Err(error());
        };
        Self::new(month, day).ok_or_else(error)
    }
}

impl TryFrom<String> for MonthDay {
    type Error = MonthDayError;

    fn try_from(text: String) -> Result<Self, Self::Error> {
        text.parse()
    }
}

impl From<MonthDay> for String {
    fn from(day: MonthDay) -> Self {
        day.to_string()
    }
}

/// The days a theme is in season, from `from` to `to`, both included.
/// A range whose end comes before its start runs across the new year,
/// so `12-01` to `01-06` covers December and the first days of January.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Schedule {
    pub from: MonthDay,
    pub to: MonthDay,
}

impl Schedule {
    /// Whether `day` falls in the range.
    #[must_use]
    pub fn contains(&self, day: MonthDay) -> bool {
        if self.from <= self.to {
            self.from <= day && day <= self.to
        } else {
            day >= self.from || day <= self.to
        }
    }

    /// How many days the range covers, counting February 29, so from 1
    /// for a single day to 366 for the whole year.
    #[must_use]
    pub fn days(&self) -> u16 {
        let (from, to) = (self.from.ordinal(), self.to.ordinal());
        if from <= to {
            to - from + 1
        } else {
            YEAR_DAYS - (from - to) + 1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn day(text: &str) -> MonthDay {
        text.parse().expect("day")
    }

    #[test]
    fn reads_days_of_the_year() {
        assert_eq!(MonthDay::new(12, 1), Some(day("12-01")));
        assert_eq!(day("02-29"), MonthDay::new(2, 29).expect("leap day"));
        assert_eq!(day("01-31").to_string(), "01-31");
        for bad in [
            "", "1-01", "01-1", "001-01", "13-01", "00-10", "04-31", "02-30", "01-00", "ab-cd",
            "01/02", "+1-01", "01-01-01",
        ] {
            assert!(bad.parse::<MonthDay>().is_err(), "{bad:?} should not read");
        }
    }

    #[test]
    fn a_range_within_the_year() {
        let spring = Schedule {
            from: day("03-20"),
            to: day("05-31"),
        };
        assert!(spring.contains(day("03-20")));
        assert!(spring.contains(day("04-15")));
        assert!(spring.contains(day("05-31")));
        assert!(!spring.contains(day("03-19")));
        assert!(!spring.contains(day("06-01")));
    }

    #[test]
    fn a_range_across_the_new_year() {
        let winter = Schedule {
            from: day("12-01"),
            to: day("01-06"),
        };
        assert!(winter.contains(day("12-01")));
        assert!(winter.contains(day("12-31")));
        assert!(winter.contains(day("01-01")));
        assert!(winter.contains(day("01-06")));
        assert!(!winter.contains(day("01-07")));
        assert!(!winter.contains(day("11-30")));
    }

    #[test]
    fn a_single_day() {
        let halloween = Schedule {
            from: day("10-31"),
            to: day("10-31"),
        };
        assert!(halloween.contains(day("10-31")));
        assert!(!halloween.contains(day("10-30")));
        assert!(!halloween.contains(day("11-01")));
    }

    #[test]
    fn counts_the_days_of_a_range() {
        let range = |from: &str, to: &str| Schedule {
            from: day(from),
            to: day(to),
        };
        assert_eq!(range("10-31", "10-31").days(), 1);
        assert_eq!(range("01-01", "01-31").days(), 31);
        assert_eq!(range("02-01", "03-01").days(), 30);
        assert_eq!(range("12-01", "01-06").days(), 37);
        assert_eq!(range("12-31", "01-01").days(), 2);
        assert_eq!(range("01-01", "12-31").days(), 366);
        assert_eq!(range("01-02", "01-01").days(), 366);
    }

    #[test]
    fn reads_and_writes_json() {
        let schedule: Schedule =
            serde_json::from_str(r#"{ "from": "12-01", "to": "01-06" }"#).expect("schedule");
        assert_eq!(schedule.from, day("12-01"));
        assert_eq!(
            serde_json::to_value(schedule).expect("json"),
            serde_json::json!({ "from": "12-01", "to": "01-06" })
        );
        assert!(serde_json::from_str::<Schedule>(r#"{ "from": "12-32", "to": "01-06" }"#).is_err());
    }
}
