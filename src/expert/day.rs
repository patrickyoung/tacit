//! Calendar days without a clock. A day is a count of days from 1970-01-01 and is written
//! `2026-12-04`. An expert's brief carries the day, so that "next Friday" can become a real
//! day, and a view can place whatever holds one. Only [`here`] asks the machine anything, and
//! only the app calls it.
use std::collections::BTreeMap;

/// The days a build is told. An expert never looks at a clock: whoever starts the build says
/// what day it is, which keeps a build the same wherever and whenever it is tested.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Calendar {
    /// The day the build runs on.
    pub today: Option<i64>,
    /// The day each thought was said on, where the journal knows.
    pub said: BTreeMap<u64, i64>,
}

const WEEKDAYS: [&str; 7] = [
    "Sunday",
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
];
const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

// Both ways by Howard Hinnant's civil-day arithmetic: years are counted from March, so the
// leap day is the last of its year, in eras of 400 years, each 146,097 days long.
fn number(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let (era, of_era) = (year.div_euclid(400), year.rem_euclid(400));
    let of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = of_era * 365 + of_era / 4 - of_era / 100 + of_year;
    era * 146_097 + day_of_era - 719_468
}
/// The year, month and day of a day.
pub fn date(day: i64) -> (i64, i64, i64) {
    let day = day + 719_468;
    let (era, of_era) = (day.div_euclid(146_097), day.rem_euclid(146_097));
    let year = (of_era - of_era / 1460 + of_era / 36_524 - of_era / 146_096) / 365;
    let of_year = of_era - (365 * year + year / 4 - year / 100);
    let march = (5 * of_year + 2) / 153;
    let date = of_year - (153 * march + 2) / 5 + 1;
    let month = if march < 10 { march + 3 } else { march - 9 };
    let year = year + era * 400 + i64::from(month <= 2);
    (year, month, date)
}
/// The day a value names, when it is written as `2026-12-04` and there is such a day.
pub fn of(value: &str) -> Option<i64> {
    let bytes = value.as_bytes();
    if bytes.len() != 10 || bytes[4] != b'-' || bytes[7] != b'-' {
        return None;
    }
    let part = |from: usize, to: usize| {
        let digits = &bytes[from..to];
        let number = digits.iter().all(u8::is_ascii_digit);
        number.then(|| {
            digits
                .iter()
                .fold(0, |sum, b| sum * 10 + i64::from(b - b'0'))
        })
    };
    let (year, month, day) = (part(0, 4)?, part(5, 7)?, part(8, 10)?);
    let number = number(year, month, day);
    // Only a real day comes back as it went in: there is no 31st of February.
    (date(number) == (year, month, day)).then_some(number)
}
pub fn iso(day: i64) -> String {
    let (year, month, date) = date(day);
    format!("{year:04}-{month:02}-{date:02}")
}
pub fn weekday(day: i64) -> &'static str {
    // The first day of 1970 was a Thursday.
    WEEKDAYS[(day + 4).rem_euclid(7) as usize]
}
/// "Friday 2026-11-13", as a brief says a day.
pub fn full(day: i64) -> String {
    format!("{} {}", weekday(day), iso(day))
}
/// "4 Dec", or "4 Dec 2027" when the year is not the one in hand.
pub fn short(day: i64, year: Option<i64>) -> String {
    let (its, month, date) = date(day);
    let month = MONTHS[(month - 1) as usize];
    match year == Some(its) {
        true => format!("{date} {month}"),
        false => format!("{date} {month} {its}"),
    }
}
/// The first day of a month.
pub fn first(year: i64, month: i64) -> i64 {
    number(year, month, 1)
}
/// A month's name as an axis says it: "Dec".
pub fn month(month: i64) -> &'static str {
    MONTHS[(month - 1).rem_euclid(12) as usize]
}
/// The day it is at a moment, in a place whose clocks run `offset` minutes ahead of UTC.
pub fn at(unix_ms: u64, offset: i64) -> i64 {
    (unix_ms as i64 / 1000 + offset * 60).div_euclid(86_400)
}
/// The day it is on this machine at a moment. All it asks the machine is how far its clocks
/// stood from UTC then; where the machine cannot say, the day is UTC's.
pub fn here(unix_ms: u64) -> i64 {
    let nanos = i128::from(unix_ms) * 1_000_000;
    let moment = time::OffsetDateTime::from_unix_timestamp_nanos(nanos).ok();
    let offset = moment.and_then(|moment| time::UtcOffset::local_offset_at(moment).ok());
    at(
        unix_ms,
        offset.map_or(0, |offset| i64::from(offset.whole_minutes())),
    )
}

/// The units a span is counted in.
pub const UNITS: [&str; 5] = ["minute", "hour", "day", "week", "month"];
/// Whether a value reads as a length of time: a number, or a range of two, and a unit, as
/// `3 days`, `0.5 days` or `2-3 weeks`.
pub fn span(value: &str) -> bool {
    let Some((amount, unit)) = value.split_once(' ') else {
        return false;
    };
    let digits = |text: &str| {
        !text.is_empty() && text.len() <= 6 && text.bytes().all(|b| b.is_ascii_digit())
    };
    let number = |text: &str| match text.split_once('.') {
        Some((whole, part)) => digits(whole) && digits(part),
        None => digits(text),
    };
    let amount = match amount.split_once('-') {
        Some((low, high)) => number(low) && number(high),
        None => number(amount),
    };
    amount && UNITS.contains(&unit.strip_suffix('s').unwrap_or(unit))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_day_is_read_and_written_the_same() {
        assert_eq!(of("1970-01-01"), Some(0));
        assert_eq!(iso(0), "1970-01-01");
        assert_eq!(of("2026-11-13"), Some(20_770));
        assert_eq!(full(20_770), "Friday 2026-11-13");
        assert_eq!(weekday(of("2026-12-04").unwrap()), "Friday");
        assert_eq!(weekday(of("2027-03-31").unwrap()), "Wednesday");
        assert_eq!(weekday(of("1969-12-31").unwrap()), "Wednesday");
        assert_eq!(of("2000-03-01").unwrap() - of("2000-02-28").unwrap(), 2);
        assert_eq!(of("2100-03-01").unwrap() - of("2100-02-28").unwrap(), 1);
        // Every day of four centuries comes back as it was written.
        let (from, to) = (of("1900-01-01").unwrap(), of("2300-01-01").unwrap());
        assert_eq!(to - from, 146_097);
        assert!((from..to).all(|day| of(&iso(day)) == Some(day)));
    }
    #[test]
    fn only_a_real_day_written_in_full_is_a_day() {
        let not = [
            "",
            "2026-02-30",
            "2026-13-01",
            "2026-00-10",
            "2026-11-00",
            "2027-02-29",
            "2026-1-5",
            "26-11-13",
            "2026/11/13",
            "2026-11-13 ",
            "next Friday",
            "December 4",
            "2026-11-1३",
            "+026-11-13",
        ];
        for value in not {
            assert_eq!(of(value), None, "{value:?}");
        }
        assert!(of("2028-02-29").is_some());
    }
    #[test]
    fn a_day_reads_short_for_a_column() {
        let day = of("2026-12-04").unwrap();
        assert_eq!(short(day, Some(2026)), "4 Dec");
        assert_eq!(short(day, Some(2027)), "4 Dec 2026");
        assert_eq!(short(of("2027-01-15").unwrap(), None), "15 Jan 2027");
    }
    #[test]
    fn the_day_depends_on_where_the_clock_is() {
        // 2026-11-14 01:30 UTC is still the evening of the 13th in New York.
        let moment = (of("2026-11-14").unwrap() as u64 * 86_400 + 5400) * 1000;
        assert_eq!(iso(at(moment, 0)), "2026-11-14");
        assert_eq!(iso(at(moment, -300)), "2026-11-13");
        assert_eq!(iso(at(moment, 600)), "2026-11-14");
        assert_eq!(iso(at(0, -60)), "1969-12-31");
    }
    #[test]
    fn a_span_is_a_number_and_a_unit() {
        for value in [
            "3 days",
            "1 day",
            "0.5 days",
            "2-3 weeks",
            "1 week",
            "90 minutes",
            "6 months",
            "1.5-2 hours",
        ] {
            assert!(span(value), "{value:?}");
        }
        for value in [
            "",
            "days",
            "3",
            "3days",
            "three days",
            "about a week",
            "3 fortnights",
            "3  days",
            "-3 days",
            "3- days",
            "1.5.2 days",
            ". days",
            "3 days ",
            "2 to 3 weeks",
            "3 dayss",
        ] {
            assert!(!span(value), "{value:?}");
        }
    }
}
