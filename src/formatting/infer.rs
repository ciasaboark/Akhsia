//! Decides what kind of values a column holds, from its metadata or from a sample of its values.

use super::DataKind;
use super::duration::{DurationShape, DurationUnit, parse_duration};
use super::moment::parse_temporal;
use super::number_template::Decimal;

/// How many non-null values are looked at when inferring a column.
pub(crate) const INFERENCE_SAMPLE_SIZE: usize = 200;

/// Infers the kind of a column from its non-null values.
///
/// Every sampled value must agree, so one column is always formatted one way. Values that look
/// like identifiers (`00123`) keep the column as text.
pub(crate) fn infer_kind<'a>(values: impl Iterator<Item = &'a str>) -> DataKind {
    let samples: Vec<&str> = values.take(INFERENCE_SAMPLE_SIZE).collect();
    if samples.is_empty() {
        return DataKind::Text;
    }
    if samples.iter().all(|value| is_boolean_word(value)) {
        return DataKind::Boolean;
    }
    if samples.iter().all(|value| is_plain_number(value)) {
        return DataKind::Number;
    }
    let temporal: Vec<_> = samples.iter().map(|value| parse_temporal(value)).collect();
    if temporal.iter().all(Option::is_some) {
        let all = || temporal.iter().flatten();
        if all().all(|parts| parts.has_date && !parts.has_time) {
            return DataKind::Date;
        }
        if all().all(|parts| parts.has_date) {
            return DataKind::DateTime;
        }
        if all().all(|parts| !parts.has_date && parts.has_time) {
            return DataKind::Time;
        }
    }
    let durations: Vec<_> = samples.iter().map(|value| parse_duration(value, DurationUnit::Seconds)).collect();
    if durations
        .iter()
        .all(|parsed| parsed.is_some_and(|parsed| parsed.shape != DurationShape::Plain))
    {
        let one_day = 24 * 3_600_000;
        let needs_duration = durations
            .iter()
            .flatten()
            .any(|parsed| parsed.shape == DurationShape::Explicit || parsed.millis < 0 || parsed.millis >= one_day);
        if needs_duration {
            return DataKind::Duration;
        }
    }
    DataKind::Text
}

/// The word forms that count as booleans when no metadata says so.
pub(crate) fn is_boolean_word(value: &str) -> bool {
    matches!(value.trim().to_ascii_lowercase().as_str(), "true" | "false" | "t" | "f" | "yes" | "no" | "y" | "n")
}

/// Parses every boolean spelling, including `1` and `0`.
pub(crate) fn parse_boolean(value: &str) -> Option<bool> {
    match value.trim().to_ascii_lowercase().as_str() {
        "true" | "t" | "yes" | "y" | "1" => Some(true),
        "false" | "f" | "no" | "n" | "0" => Some(false),
        _ => None,
    }
}

/// True for plain decimal text that is not an identifier with leading zeros.
fn is_plain_number(value: &str) -> bool {
    let value = value.trim();
    if value.bytes().any(|byte| byte == b'e' || byte == b'E') {
        return false;
    }
    let digits = value.trim_start_matches(['-', '+']);
    let leading_zero = digits.starts_with('0') && digits.as_bytes().get(1).is_some_and(u8::is_ascii_digit);
    !leading_zero && Decimal::parse(value).is_some()
}

#[cfg(test)]
mod tests {
    use super::infer_kind;
    use crate::formatting::DataKind;

    fn kind(values: &[&str]) -> DataKind {
        infer_kind(values.iter().copied())
    }

    #[test]
    fn numbers_dates_and_words_are_recognized() {
        assert_eq!(kind(&["1", "2.5", "-3"]), DataKind::Number);
        assert_eq!(kind(&["2024-01-02", "2024-02-03"]), DataKind::Date);
        assert_eq!(kind(&["2024-01-02 10:00:00", "2024-02-03"]), DataKind::DateTime);
        assert_eq!(kind(&["10:00:00", "23:59"]), DataKind::Time);
        assert_eq!(kind(&["true", "False", "T"]), DataKind::Boolean);
        assert_eq!(kind(&["apple", "pear"]), DataKind::Text);
        assert_eq!(kind(&[]), DataKind::Text);
    }

    #[test]
    fn identifiers_with_leading_zeros_stay_text() {
        assert_eq!(kind(&["00123", "00456"]), DataKind::Text);
        assert_eq!(kind(&["0", "0.5", "10"]), DataKind::Number);
        assert_eq!(kind(&["1e5", "2"]), DataKind::Text);
    }

    #[test]
    fn ones_and_zeros_are_numbers_not_booleans() {
        assert_eq!(kind(&["1", "0", "1"]), DataKind::Number);
    }

    #[test]
    fn one_stray_value_makes_the_column_text() {
        assert_eq!(kind(&["1", "2", "n/a"]), DataKind::Text);
    }

    #[test]
    fn clock_text_is_a_time_unless_a_value_needs_a_duration() {
        assert_eq!(kind(&["12:30:00", "08:00:00"]), DataKind::Time);
        assert_eq!(kind(&["12:30:00", "36:00:00"]), DataKind::Duration);
        assert_eq!(kind(&["-01:00:00", "00:30:00"]), DataKind::Duration);
        assert_eq!(kind(&["PT5M", "PT1H"]), DataKind::Duration);
        assert_eq!(kind(&["1 day 02:00:00"]), DataKind::Duration);
    }
}
