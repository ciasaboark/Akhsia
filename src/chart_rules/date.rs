//! Rules on dates. Pure: the day a rule counts from is given, never read from the clock, so every
//! rule can be tested for any day. Weeks run from Monday to Sunday.

use chrono::{Datelike, Duration, NaiveDate};

use crate::formatting::parse_temporal;
use crate::state::DateOpV1;

/// What a date rule accepts.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum DateTest {
    /// The rule asks nothing: it is not filled in, or what it was given makes no sense.
    Open,
    /// Every day from the first to the last, both included.
    Days(NaiveDate, NaiveDate),
    /// The day of the week, 1 (Monday) to 7.
    DayOfWeek(u32),
    /// The month, 1 to 12.
    Month(u32),
    /// The day of the month, 1 to 31.
    DayOfMonth(u32),
}

/// Reads a day written `YYYY-MM-DD`.
pub(crate) fn parse_day(text: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(text.trim(), "%Y-%m-%d").ok()
}

/// The day a stored value falls on: a date, or a date with a time. A time alone has none.
pub(crate) fn day_of(value: &str) -> Option<NaiveDate> {
    let parts = parse_temporal(value).filter(|parts| parts.has_date)?;
    NaiveDate::from_ymd_opt(parts.year, parts.month, parts.day)
}

fn first_of_month(year: i32, month: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(year, month, 1).expect("every month has a first day")
}

/// The year and month that are `by` months from a month, in either direction.
fn shift_months(year: i32, month: u32, by: i32) -> (i32, u32) {
    let index = year * 12 + month as i32 - 1 + by;
    (index.div_euclid(12), index.rem_euclid(12) as u32 + 1)
}

/// The first and last day of the `months` months from `by` of them away from the one a day is in,
/// counted from the first month of a block (`block` months long: 1 for a month, 3 for a quarter).
fn block_range(today: NaiveDate, block: u32, by: i32) -> DateTest {
    let first = (today.month() - 1) / block * block + 1;
    let (year, month) = shift_months(today.year(), first, by * block as i32);
    let (next_year, next_month) = shift_months(year, month, block as i32);
    DateTest::Days(first_of_month(year, month), first_of_month(next_year, next_month) - Duration::days(1))
}

fn week_start(day: NaiveDate) -> NaiveDate {
    day - Duration::days(i64::from(day.weekday().num_days_from_monday()))
}

fn year_range(today: NaiveDate, by: i32) -> DateTest {
    let year = today.year() + by;
    DateTest::Days(first_of_month(year, 1), first_of_month(year, 12) + Duration::days(30))
}

fn one_day(day: NaiveDate) -> DateTest {
    DateTest::Days(day, day)
}

/// Works out what a rule accepts. `from` and `to` are days written `YYYY-MM-DD` and `number` is the
/// day, month or day of the month a rule on a part of the date asks for; `today` is the day the
/// relative rules count from.
pub(crate) fn test_for(op: DateOpV1, from: &str, to: &str, number: u32, today: NaiveDate) -> DateTest {
    use DateOpV1 as D;
    match op {
        D::Equals => parse_day(from).map_or(DateTest::Open, one_day),
        D::Before => parse_day(from).map_or(DateTest::Open, |day| DateTest::Days(NaiveDate::MIN, day - Duration::days(1))),
        D::After => parse_day(from).map_or(DateTest::Open, |day| DateTest::Days(day + Duration::days(1), NaiveDate::MAX)),
        D::Between => match (parse_day(from), parse_day(to)) {
            (Some(from), Some(to)) => DateTest::Days(from.min(to), from.max(to)),
            _ => DateTest::Open,
        },
        D::Yesterday => one_day(today - Duration::days(1)),
        D::Today => one_day(today),
        D::Tomorrow => one_day(today + Duration::days(1)),
        D::LastWeek => DateTest::Days(week_start(today) - Duration::days(7), week_start(today) - Duration::days(1)),
        D::ThisWeek => DateTest::Days(week_start(today), week_start(today) + Duration::days(6)),
        D::NextWeek => DateTest::Days(week_start(today) + Duration::days(7), week_start(today) + Duration::days(13)),
        D::LastMonth => block_range(today, 1, -1),
        D::ThisMonth => block_range(today, 1, 0),
        D::NextMonth => block_range(today, 1, 1),
        D::LastQuarter => block_range(today, 3, -1),
        D::ThisQuarter => block_range(today, 3, 0),
        D::NextQuarter => block_range(today, 3, 1),
        D::LastYear => year_range(today, -1),
        D::ThisYear => year_range(today, 0),
        D::NextYear => year_range(today, 1),
        D::YearToDate => DateTest::Days(first_of_month(today.year(), 1), today),
        D::DayOfWeek if (1..=7).contains(&number) => DateTest::DayOfWeek(number),
        D::Month if (1..=12).contains(&number) => DateTest::Month(number),
        D::DayOfMonth if (1..=31).contains(&number) => DateTest::DayOfMonth(number),
        D::DayOfWeek | D::Month | D::DayOfMonth => DateTest::Open,
    }
}

/// Whether a stored value passes. A value with no date in it passes nothing.
pub(crate) fn passes(test: &DateTest, value: Option<&str>) -> bool {
    if *test == DateTest::Open {
        return true;
    }
    let Some(day) = value.and_then(day_of) else {
        return false;
    };
    match test {
        DateTest::Open => true,
        DateTest::Days(first, last) => *first <= day && day <= *last,
        DateTest::DayOfWeek(wanted) => day.weekday().number_from_monday() == *wanted,
        DateTest::Month(wanted) => day.month() == *wanted,
        DateTest::DayOfMonth(wanted) => day.day() == *wanted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use DateOpV1::*;

    fn day(text: &str) -> NaiveDate {
        parse_day(text).unwrap()
    }

    /// Whether `value` passes the rule `op` when it is `today`.
    fn on(op: DateOpV1, today: &str, value: &str) -> bool {
        passes(&test_for(op, "", "", 0, day(today)), Some(value))
    }

    fn range_of(op: DateOpV1, today: &str) -> (NaiveDate, NaiveDate) {
        match test_for(op, "", "", 0, day(today)) {
            DateTest::Days(first, last) => (first, last),
            other => panic!("{op:?} is {other:?}"),
        }
    }

    #[test]
    fn days_are_read_as_year_month_day() {
        assert_eq!(parse_day("2024-02-29"), Some(day("2024-02-29")));
        assert_eq!(parse_day(" 2024-05-15 "), Some(day("2024-05-15")));
        assert_eq!(parse_day("2023-02-29"), None, "2023 was not a leap year");
        assert_eq!(parse_day("15/05/2024"), None);
        assert_eq!(parse_day(""), None);
    }

    #[test]
    fn a_value_is_on_the_day_it_names_with_or_without_a_time_and_a_time_alone_has_none() {
        assert_eq!(day_of("2024-05-15"), Some(day("2024-05-15")));
        assert_eq!(day_of("2024-05-15 23:59:59"), Some(day("2024-05-15")));
        assert_eq!(day_of("2024-05-15T00:00:00Z"), Some(day("2024-05-15")));
        assert_eq!(day_of("14:30"), None);
        assert_eq!(day_of("soon"), None);
        assert_eq!(day_of(""), None);
    }

    #[test]
    fn equals_before_after_and_between_use_the_days_given() {
        let test = |op, from, to| test_for(op, from, to, 0, day("2024-01-01"));
        let pass = |test: &DateTest, value| passes(test, Some(value));
        let equals = test(Equals, "2024-05-15", "");
        assert!(pass(&equals, "2024-05-15") && pass(&equals, "2024-05-15 10:00:00") && !pass(&equals, "2024-05-14"));
        let before = test(Before, "2024-05-15", "");
        assert!(pass(&before, "2024-05-14") && !pass(&before, "2024-05-15") && !pass(&before, "2024-05-16"));
        let after = test(After, "2024-05-15", "");
        assert!(pass(&after, "2024-05-16") && !pass(&after, "2024-05-15") && !pass(&after, "2024-05-14"));
        let between = test(Between, "2024-05-10", "2024-05-20");
        assert!(pass(&between, "2024-05-10") && pass(&between, "2024-05-20") && pass(&between, "2024-05-15"));
        assert!(!pass(&between, "2024-05-09") && !pass(&between, "2024-05-21"));
        let backwards = test(Between, "2024-05-20", "2024-05-10");
        assert!(pass(&backwards, "2024-05-15"), "the ends may be given either way round");
    }

    #[test]
    fn a_rule_that_is_not_filled_in_asks_nothing() {
        let today = day("2024-01-01");
        assert_eq!(test_for(Equals, "", "", 0, today), DateTest::Open);
        assert_eq!(test_for(Before, "not a day", "", 0, today), DateTest::Open);
        assert_eq!(test_for(After, "", "", 0, today), DateTest::Open);
        assert_eq!(test_for(Between, "2024-05-10", "", 0, today), DateTest::Open);
        assert_eq!(test_for(DayOfWeek, "", "", 0, today), DateTest::Open);
        assert_eq!(test_for(DayOfWeek, "", "", 8, today), DateTest::Open);
        assert_eq!(test_for(Month, "", "", 13, today), DateTest::Open);
        assert_eq!(test_for(DayOfMonth, "", "", 32, today), DateTest::Open);
        assert!(passes(&DateTest::Open, Some("not a date")) && passes(&DateTest::Open, None), "so it passes even what has no date");
    }

    #[test]
    fn yesterday_today_and_tomorrow_are_single_days() {
        assert_eq!(range_of(Yesterday, "2024-03-01"), (day("2024-02-29"), day("2024-02-29")), "across a leap day");
        assert_eq!(range_of(Today, "2024-03-01"), (day("2024-03-01"), day("2024-03-01")));
        assert_eq!(range_of(Tomorrow, "2023-12-31"), (day("2024-01-01"), day("2024-01-01")), "across a year end");
    }

    #[test]
    fn weeks_run_monday_to_sunday() {
        // 2024-05-15 is a Wednesday.
        assert_eq!(range_of(ThisWeek, "2024-05-15"), (day("2024-05-13"), day("2024-05-19")));
        assert_eq!(range_of(LastWeek, "2024-05-15"), (day("2024-05-06"), day("2024-05-12")));
        assert_eq!(range_of(NextWeek, "2024-05-15"), (day("2024-05-20"), day("2024-05-26")));
        assert_eq!(range_of(ThisWeek, "2024-05-13"), (day("2024-05-13"), day("2024-05-19")), "a Monday starts its week");
        assert_eq!(range_of(ThisWeek, "2024-05-19"), (day("2024-05-13"), day("2024-05-19")), "a Sunday ends its week");
        assert_eq!(range_of(ThisWeek, "2024-01-01"), (day("2024-01-01"), day("2024-01-07")));
        assert_eq!(range_of(LastWeek, "2024-01-01"), (day("2023-12-25"), day("2023-12-31")), "across a year end");
    }

    #[test]
    fn months_cover_the_whole_month_whatever_its_length() {
        assert_eq!(range_of(ThisMonth, "2024-02-10"), (day("2024-02-01"), day("2024-02-29")));
        assert_eq!(range_of(ThisMonth, "2023-02-10"), (day("2023-02-01"), day("2023-02-28")));
        assert_eq!(range_of(LastMonth, "2024-01-31"), (day("2023-12-01"), day("2023-12-31")));
        assert_eq!(range_of(NextMonth, "2024-01-31"), (day("2024-02-01"), day("2024-02-29")));
        assert_eq!(range_of(NextMonth, "2023-12-20"), (day("2024-01-01"), day("2024-01-31")));
    }

    #[test]
    fn quarters_are_blocks_of_three_months() {
        assert_eq!(range_of(ThisQuarter, "2024-05-15"), (day("2024-04-01"), day("2024-06-30")));
        assert_eq!(range_of(ThisQuarter, "2024-01-01"), (day("2024-01-01"), day("2024-03-31")));
        assert_eq!(range_of(ThisQuarter, "2024-12-31"), (day("2024-10-01"), day("2024-12-31")));
        assert_eq!(range_of(LastQuarter, "2024-01-05"), (day("2023-10-01"), day("2023-12-31")));
        assert_eq!(range_of(NextQuarter, "2024-11-05"), (day("2025-01-01"), day("2025-03-31")));
        assert_eq!(range_of(NextQuarter, "2024-05-15"), (day("2024-07-01"), day("2024-09-30")));
    }

    #[test]
    fn years_and_year_to_date() {
        assert_eq!(range_of(ThisYear, "2024-06-01"), (day("2024-01-01"), day("2024-12-31")));
        assert_eq!(range_of(LastYear, "2024-06-01"), (day("2023-01-01"), day("2023-12-31")));
        assert_eq!(range_of(NextYear, "2024-06-01"), (day("2025-01-01"), day("2025-12-31")));
        assert_eq!(range_of(YearToDate, "2024-05-15"), (day("2024-01-01"), day("2024-05-15")));
        assert!(on(YearToDate, "2024-05-15", "2024-05-15") && !on(YearToDate, "2024-05-15", "2024-05-16"));
        assert!(!on(YearToDate, "2024-05-15", "2023-12-31"));
    }

    #[test]
    fn a_range_includes_its_first_and_last_day_and_a_time_on_them() {
        assert!(on(ThisMonth, "2024-05-15", "2024-05-01") && on(ThisMonth, "2024-05-15", "2024-05-31 23:59:59"));
        assert!(!on(ThisMonth, "2024-05-15", "2024-04-30 23:59:59") && !on(ThisMonth, "2024-05-15", "2024-06-01"));
    }

    #[test]
    fn the_parts_of_a_date() {
        let test = |op, number| test_for(op, "", "", number, day("2024-01-01"));
        // 2024-05-15 is a Wednesday.
        assert!(passes(&test(DayOfWeek, 3), Some("2024-05-15")) && !passes(&test(DayOfWeek, 4), Some("2024-05-15")));
        assert!(passes(&test(DayOfWeek, 1), Some("2024-05-13")), "Monday is 1");
        assert!(passes(&test(DayOfWeek, 7), Some("2024-05-19")), "Sunday is 7");
        assert!(passes(&test(Month, 5), Some("2024-05-15")) && !passes(&test(Month, 6), Some("2024-05-15")));
        assert!(passes(&test(DayOfMonth, 15), Some("2024-05-15")) && !passes(&test(DayOfMonth, 14), Some("2024-05-15")));
        assert!(passes(&test(DayOfMonth, 29), Some("2024-02-29")));
    }

    #[test]
    fn a_value_with_no_date_passes_no_date_rule() {
        for op in [Today, ThisWeek, YearToDate] {
            assert!(!on(op, "2024-05-15", "soon") && !on(op, "2024-05-15", "14:30"), "{op:?}");
            assert!(!passes(&test_for(op, "", "", 0, day("2024-05-15")), None), "{op:?} on a blank");
        }
        assert!(!passes(&test_for(Equals, "2024-05-15", "", 0, day("2024-05-15")), None));
        assert!(!passes(&test_for(Month, "", "", 5, day("2024-05-15")), Some("May")));
    }

    #[test]
    fn every_relative_rule_covers_the_day_it_counts_from_only_when_it_should() {
        let today = "2024-05-15";
        for (op, includes_today) in [
            (Yesterday, false), (Today, true), (Tomorrow, false), (LastWeek, false), (ThisWeek, true), (NextWeek, false), (LastMonth, false), (ThisMonth, true),
            (NextMonth, false), (LastQuarter, false), (ThisQuarter, true), (NextQuarter, false), (LastYear, false), (ThisYear, true), (NextYear, false), (YearToDate, true),
        ] {
            assert_eq!(on(op, today, today), includes_today, "{op:?}");
        }
    }
}
