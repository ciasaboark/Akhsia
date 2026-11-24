//! Rules on times of day. Pure: seconds since midnight in, a yes or no out.

use crate::formatting::parse_temporal;
use crate::state::TimeOpV1;

/// The seconds since midnight a value names. A time alone (`14:30`, `14:30:05`) and a date with a
/// time both have one; a date alone does not.
pub(crate) fn seconds_of(value: &str) -> Option<u32> {
    parse_temporal(value).filter(|parts| parts.has_time).map(|parts| parts.hour * 3600 + parts.minute * 60 + parts.second)
}

/// Reads the time a rule was given, which is a time alone: `HH:MM` or `HH:MM:SS`.
pub(crate) fn parse_rule_time(text: &str) -> Option<u32> {
    parse_temporal(text).filter(|parts| parts.has_time && !parts.has_date).map(|parts| parts.hour * 3600 + parts.minute * 60 + parts.second)
}

/// What a time rule is, once its times are read. `to` matters to a range only.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct TimeRule {
    pub(crate) op: TimeOpV1,
    pub(crate) from: u32,
    pub(crate) to: u32,
}

/// Reads a rule's times. A rule that lacks the time or times it needs asks nothing (`None`).
pub(crate) fn compile(op: TimeOpV1, from: &str, to: &str) -> Option<TimeRule> {
    let from = parse_rule_time(from)?;
    if op == TimeOpV1::Between { Some(TimeRule { op, from, to: parse_rule_time(to)? }) } else { Some(TimeRule { op, from, to: from }) }
}

/// Whether a time of day (`None` when the value has none) passes. A value with no time passes
/// "does not equal" and nothing else.
pub(crate) fn passes(rule: &TimeRule, seconds: Option<u32>) -> bool {
    let Some(seconds) = seconds else {
        return rule.op == TimeOpV1::NotEquals;
    };
    match rule.op {
        TimeOpV1::Equals => seconds == rule.from,
        TimeOpV1::NotEquals => seconds != rule.from,
        TimeOpV1::Greater => seconds > rule.from,
        TimeOpV1::Less => seconds < rule.from,
        TimeOpV1::Between => rule.from.min(rule.to) <= seconds && seconds <= rule.from.max(rule.to),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use TimeOpV1::*;

    fn rule(op: TimeOpV1, from: &str, to: &str) -> TimeRule {
        compile(op, from, to).unwrap()
    }

    fn check(rule: &TimeRule, value: &str) -> bool {
        passes(rule, seconds_of(value))
    }

    #[test]
    fn times_are_read_with_or_without_seconds_and_with_or_without_a_date() {
        assert_eq!(seconds_of("00:00:00"), Some(0));
        assert_eq!(seconds_of("12:30"), Some(12 * 3600 + 30 * 60));
        assert_eq!(seconds_of("17:45:10"), Some(17 * 3600 + 45 * 60 + 10));
        assert_eq!(seconds_of("2024-01-01 09:00:00"), Some(9 * 3600));
        assert_eq!(seconds_of("2024-01-01"), None, "a date alone has no time");
        assert_eq!(seconds_of("noon"), None);
        assert_eq!(seconds_of(""), None);
        assert_eq!(parse_rule_time("08:00"), Some(8 * 3600));
        assert_eq!(parse_rule_time("2024-01-01 08:00"), None, "a rule is given a time, not a moment");
    }

    #[test]
    fn equals_and_does_not_equal_compare_to_the_second() {
        let at = rule(Equals, "12:30:00", "");
        assert!(check(&at, "12:30") && check(&at, "12:30:00") && !check(&at, "12:30:01"));
        let not_at = rule(NotEquals, "12:30", "");
        assert!(!check(&not_at, "12:30") && check(&not_at, "12:31"));
    }

    #[test]
    fn greater_and_less_than_are_strict() {
        let later = rule(Greater, "12:30", "");
        assert!(check(&later, "12:30:01") && !check(&later, "12:30") && !check(&later, "08:00"));
        let earlier = rule(Less, "12:30", "");
        assert!(check(&earlier, "12:29:59") && !check(&earlier, "12:30") && !check(&earlier, "17:00"));
    }

    #[test]
    fn between_includes_both_ends_and_accepts_them_either_way_round() {
        let hours = rule(Between, "09:00", "17:00");
        assert!(check(&hours, "09:00") && check(&hours, "17:00:00") && check(&hours, "12:00"));
        assert!(!check(&hours, "08:59:59") && !check(&hours, "17:00:01"));
        let backwards = rule(Between, "17:00", "09:00");
        assert!(check(&backwards, "12:00"));
    }

    #[test]
    fn the_time_of_a_date_and_time_is_compared_and_a_date_alone_has_none() {
        let morning = rule(Less, "12:00", "");
        assert!(check(&morning, "2024-05-15 08:00:00"));
        assert!(!check(&morning, "2024-05-15"), "a date alone has no time to be before noon");
    }

    #[test]
    fn a_value_with_no_time_passes_only_does_not_equal() {
        for op in [Equals, Greater, Less] {
            assert!(!passes(&rule(op, "12:00", ""), None), "{op:?}");
        }
        assert!(!passes(&rule(Between, "09:00", "17:00"), None));
        assert!(passes(&rule(NotEquals, "12:00", ""), None));
        assert!(!check(&rule(Greater, "12:00", ""), "tomorrow"));
    }

    #[test]
    fn a_rule_without_its_times_asks_nothing() {
        assert_eq!(compile(Equals, "", ""), None);
        assert_eq!(compile(Greater, "late", ""), None);
        assert_eq!(compile(Between, "09:00", ""), None, "a range needs both ends");
        assert_eq!(compile(Between, "", "17:00"), None);
        assert!(compile(Less, "09:00", "").is_some(), "only a range needs the second time");
    }
}
