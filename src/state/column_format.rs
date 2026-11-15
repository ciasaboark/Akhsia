//! Per-column display formats for query-table cells (numbers, currency, percent and dates).

use serde::{Deserialize, Serialize};

const MONTH_NAMES: [&str; 12] = [
    "January", "February", "March", "April", "May", "June", "July", "August", "September",
    "October", "November", "December",
];

/// Describes how one column's values are shown on the page.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum ColumnFormatV1 {
    /// Show the value exactly as the query returned it.
    #[default]
    General,
    /// A plain number with fixed decimals and optional thousands separators.
    Number { decimals: u8, thousands: bool },
    /// A number prefixed with a currency symbol.
    Currency { symbol: String, decimals: u8 },
    /// A fraction shown as a percentage (0.25 becomes 25%).
    Percent { decimals: u8 },
    /// A date or date-time rewritten with a pattern such as `MM/dd/yyyy HH:mm`.
    Date { pattern: String },
}

impl ColumnFormatV1 {
    /// Returns true for the unformatted default, which is not written to files.
    pub(crate) fn is_general(&self) -> bool {
        matches!(self, Self::General)
    }

    /// Formats one cell's text; values that do not fit the format are returned unchanged.
    pub(crate) fn apply(&self, text: &str) -> String {
        match self {
            Self::General => text.to_string(),
            Self::Number { decimals, thousands } => parse_number(text)
                .map(|value| format_number(value, *decimals, *thousands))
                .unwrap_or_else(|| text.to_string()),
            Self::Currency { symbol, decimals } => parse_number(text)
                .map(|value| {
                    let body = format_number(value.abs(), *decimals, true);
                    if value < 0.0 {
                        format!("-{symbol}{body}")
                    } else {
                        format!("{symbol}{body}")
                    }
                })
                .unwrap_or_else(|| text.to_string()),
            Self::Percent { decimals } => parse_number(text)
                .map(|value| format!("{}%", format_number(value * 100.0, *decimals, false)))
                .unwrap_or_else(|| text.to_string()),
            Self::Date { pattern } => parse_date_time(text)
                .map(|parts| format_date_time(&parts, pattern))
                .unwrap_or_else(|| text.to_string()),
        }
    }
}

/// Parses a plain decimal number, ignoring surrounding whitespace.
fn parse_number(text: &str) -> Option<f64> {
    let value: f64 = text.trim().parse().ok()?;
    value.is_finite().then_some(value)
}

/// Formats a number with fixed decimals and optional thousands separators.
fn format_number(value: f64, decimals: u8, thousands: bool) -> String {
    let raw = format!("{value:.*}", usize::from(decimals));
    if !thousands {
        return raw;
    }
    let (sign, rest) = match raw.strip_prefix('-') {
        Some(rest) => ("-", rest),
        None => ("", raw.as_str()),
    };
    let (integer, fraction) = match rest.split_once('.') {
        Some((integer, fraction)) => (integer, Some(fraction)),
        None => (rest, None),
    };
    let mut grouped = String::new();
    for (index, digit) in integer.chars().enumerate() {
        if index > 0 && (integer.len() - index) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    match fraction {
        Some(fraction) => format!("{sign}{grouped}.{fraction}"),
        None => format!("{sign}{grouped}"),
    }
}

/// Date and time components read from result text.
struct DateTimeParts {
    year: u32,
    month: u32,
    day: u32,
    hour: u32,
    minute: u32,
    second: u32,
}

/// Parses `YYYY-MM-DD` optionally followed by `HH:MM[:SS]` after a space or `T`.
fn parse_date_time(text: &str) -> Option<DateTimeParts> {
    let text = text.trim();
    let (date, time) = match text.find([' ', 'T']) {
        Some(index) => (&text[..index], Some(&text[index + 1..])),
        None => (text, None),
    };
    let mut date_parts = date.split('-');
    let year: u32 = date_parts.next()?.parse().ok()?;
    let month: u32 = date_parts.next()?.parse().ok()?;
    let day: u32 = date_parts.next()?.parse().ok()?;
    if date_parts.next().is_some() || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    let (mut hour, mut minute, mut second) = (0, 0, 0);
    if let Some(time) = time {
        let time = time.split(['.', 'Z', '+']).next().unwrap_or("");
        let mut time_parts = time.split(':');
        hour = time_parts.next()?.parse().ok()?;
        minute = time_parts.next()?.parse().ok()?;
        second = time_parts.next().map_or(Some(0), |part| part.parse().ok())?;
        if hour > 23 || minute > 59 || second > 59 {
            return None;
        }
    }
    Some(DateTimeParts { year, month, day, hour, minute, second })
}

/// Rewrites parsed date parts with a token pattern (yyyy, yy, MMMM, MMM, MM, dd, HH, mm, ss).
fn format_date_time(parts: &DateTimeParts, pattern: &str) -> String {
    let month_name = MONTH_NAMES[(parts.month - 1) as usize];
    let tokens: [(&str, String); 9] = [
        ("yyyy", format!("{:04}", parts.year)),
        ("yy", format!("{:02}", parts.year % 100)),
        ("MMMM", month_name.to_string()),
        ("MMM", month_name[..3].to_string()),
        ("MM", format!("{:02}", parts.month)),
        ("dd", format!("{:02}", parts.day)),
        ("HH", format!("{:02}", parts.hour)),
        ("mm", format!("{:02}", parts.minute)),
        ("ss", format!("{:02}", parts.second)),
    ];
    let mut output = String::new();
    let mut rest = pattern;
    'outer: while !rest.is_empty() {
        for (token, value) in &tokens {
            if let Some(next) = rest.strip_prefix(token) {
                output.push_str(value);
                rest = next;
                continue 'outer;
            }
        }
        let mut chars = rest.chars();
        if let Some(ch) = chars.next() {
            output.push(ch);
        }
        rest = chars.as_str();
    }
    output
}

#[cfg(test)]
mod tests {
    use super::ColumnFormatV1;

    #[test]
    fn numbers_get_decimals_and_thousands_separators() {
        let format = ColumnFormatV1::Number { decimals: 2, thousands: true };
        assert_eq!(format.apply("1234567.891"), "1,234,567.89");
        assert_eq!(format.apply("-1234.5"), "-1,234.50");
        assert_eq!(format.apply("12"), "12.00");
    }

    #[test]
    fn currency_percent_and_non_numeric_values() {
        let currency = ColumnFormatV1::Currency { symbol: "$".into(), decimals: 2 };
        assert_eq!(currency.apply("2299.08"), "$2,299.08");
        assert_eq!(currency.apply("-5"), "-$5.00");
        assert_eq!(ColumnFormatV1::Percent { decimals: 1 }.apply("0.4356"), "43.6%");
        assert_eq!(currency.apply("NULL"), "NULL");
        assert_eq!(currency.apply(""), "");
    }

    #[test]
    fn dates_are_reformatted_with_patterns() {
        let date = ColumnFormatV1::Date { pattern: "MM/dd/yyyy".into() };
        assert_eq!(date.apply("2025-10-04"), "10/04/2025");
        assert_eq!(date.apply("2025-10-04 19:51:00"), "10/04/2025");
        let long = ColumnFormatV1::Date { pattern: "MMM dd, yyyy HH:mm".into() };
        assert_eq!(long.apply("2025-10-04T19:51:00"), "Oct 04, 2025 19:51");
        assert_eq!(date.apply("not a date"), "not a date");
    }

    #[test]
    fn general_format_round_trips_through_serde_as_default() {
        let format = ColumnFormatV1::Percent { decimals: 2 };
        let json = serde_json::to_string(&format).unwrap();
        assert_eq!(serde_json::from_str::<ColumnFormatV1>(&json).unwrap(), format);
        assert!(ColumnFormatV1::default().is_general());
    }
}
