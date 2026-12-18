use relm4::gtk::glib;

/// Represents one parsed date format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DateToken {
    /// Year token using either `YY` or `YYYY`.
    Year(usize),
    /// Month token using either `M` or `MM`.
    Month(usize),
    /// Day token using either `D` or `DD`.
    Day(usize),
    /// Literal separator text.
    Literal(String),
}

/// Represents one parsed time format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TimeToken {
    /// 12-hour token using either `h` or `hh`.
    Hour12(usize),
    /// 24-hour token using either `H` or `HH`.
    Hour24(usize),
    /// Minute token using either `m` or `mm`.
    Minute(usize),
    /// Second token using either `s` or `ss`.
    Second(usize),
    /// AM/PM token using either `a` or `aa`.
    AmPm(usize),
    /// Literal separator text.
    Literal(String),
}

/// Stores a parsed date value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ParsedDate {
    /// Four-digit year.
    pub(super) year: i32,
    /// One-based month.
    pub(super) month: i32,
    /// One-based day of month.
    pub(super) day: i32,
}

/// Stores a parsed or selected time value.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct ParsedTime {
    /// Hour in the same 12/24-hour domain used by the format string.
    pub(super) hour: i32,
    /// Minute.
    pub(super) minute: i32,
    /// Second.
    pub(super) second: i32,
    /// Whether the 12-hour value is PM.
    pub(super) is_pm: bool,
}

/// Stores the reference date used when resolving smart prompt defaults.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct DateReference {
    /// Four-digit year.
    pub(super) year: i32,
    /// One-based month.
    pub(super) month: i32,
    /// One-based day of month.
    pub(super) day: i32,
}

impl DateReference {
    /// Builds a reference date from the supplied calendar fields.
    pub(super) fn new(year: i32, month: i32, day: i32) -> Self {
        Self { year, month, day }
    }

    /// Returns the reference date moved forward or backward by the supplied number of days.
    fn add_days(self, offset: i64) -> Self {
        let days = days_from_civil(self.year, self.month, self.day) + offset;
        let (year, month, day) = civil_from_days(days);
        Self { year, month, day }
    }

    /// Returns the weekday as a Sunday-based index where Sunday is 0 and Saturday is 6.
    fn weekday_sunday_based(self) -> i64 {
        (days_from_civil(self.year, self.month, self.day) + 4).rem_euclid(7)
    }
}

/// Returns the current local date as a reference for smart prompt resolution.
pub(super) fn current_local_date_reference() -> Option<DateReference> {
    let now = glib::DateTime::now_local().ok()?;
    Some(DateReference::new(
        now.year(),
        now.month(),
        now.day_of_month(),
    ))
}

/// Stores split date/time portions for a date-time format.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DateTimeFormatParts {
    /// Date format portion.
    pub(super) date_format: String,
    /// Literal separator between the date and time portions.
    pub(super) separator: String,
    /// Time format portion.
    pub(super) time_format: String,
}

/// Validates a date format and returns a helpful error on failure.
pub(super) fn validate_date_format(format: &str) -> Result<(), String> {
    parse_date_format(format).map(|_| ())
}

/// Parses a date string according to the configured date prompt format.
pub(super) fn parse_date(value: &str, format: &str) -> Result<ParsedDate, String> {
    let tokens = parse_date_format(format)?;
    let parsed = parse_date_tokens(&tokens, value, 0, 0, ParsedDate::default())
        .ok_or_else(|| format!("Value must match the expected date format: {format}."))?;
    if !(1..=12).contains(&parsed.month) {
        return Err(String::from("Date month is out of range."));
    }
    if parsed.day < 1 || parsed.day > days_in_month(parsed.year, parsed.month) {
        return Err(String::from("Date day is out of range."));
    }
    Ok(parsed)
}

/// Formats numeric date parts using the configured prompt date format.
pub(super) fn format_date(year: i32, month: i32, day: i32, format: &str) -> String {
    let tokens = parse_date_format(format).unwrap_or_else(|_| {
        parse_date_format("YYYY-MM-DD").expect("the built-in date format should be valid")
    });
    let mut output = String::new();
    for token in tokens {
        match token {
            DateToken::Year(2) => output.push_str(&format!("{:02}", year.rem_euclid(100))),
            DateToken::Year(_) => output.push_str(&format!("{year:04}")),
            DateToken::Month(2) => output.push_str(&format!("{month:02}")),
            DateToken::Month(_) => output.push_str(&month.to_string()),
            DateToken::Day(2) => output.push_str(&format!("{day:02}")),
            DateToken::Day(_) => output.push_str(&day.to_string()),
            DateToken::Literal(value) => output.push_str(&value),
        }
    }
    output
}

/// Resolves the `today` smart date value against a supplied reference date.
pub(super) fn resolve_today_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, 0, format)
}

/// Resolves the `tomorrow` smart date value against a supplied reference date.
pub(super) fn resolve_tomorrow_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, 1, format)
}

/// Resolves the `yesterday` smart date value against a supplied reference date.
pub(super) fn resolve_yesterday_date(reference: DateReference, format: &str) -> String {
    format_reference_date(reference, -1, format)
}

/// Resolves the `beginning_of_week` smart date value against a supplied reference date.
pub(super) fn resolve_beginning_of_week_date(reference: DateReference, format: &str) -> String {
    let offset = -reference.weekday_sunday_based();
    format_reference_date(reference, offset, format)
}

/// Resolves the `end_of_week` smart date value against a supplied reference date.
pub(super) fn resolve_end_of_week_date(reference: DateReference, format: &str) -> String {
    let offset = 6 - reference.weekday_sunday_based();
    format_reference_date(reference, offset, format)
}

/// Applies a day offset to a reference date and renders it with the supplied format.
fn format_reference_date(reference: DateReference, offset: i64, format: &str) -> String {
    let resolved = reference.add_days(offset);
    format_date(resolved.year, resolved.month, resolved.day, format)
}

/// Parses a time string according to the configured time prompt format.
pub(super) fn parse_time(value: &str, format: &str) -> Result<ParsedTime, String> {
    let (tokens, uses_12_hour) = parse_time_format(format)?;
    let parsed = parse_time_tokens(&tokens, value, 0, 0, ParsedTime::default())
        .ok_or_else(|| format!("Value must match the expected time format: {format}."))?;
    if uses_12_hour && !(1..=12).contains(&parsed.hour) {
        return Err(String::from("Time hour must be between 1 and 12."));
    }
    if !uses_12_hour && !(0..=23).contains(&parsed.hour) {
        return Err(String::from("Time hour must be between 0 and 23."));
    }
    if !(0..=59).contains(&parsed.minute) {
        return Err(String::from("Time minute must be between 0 and 59."));
    }
    if !(0..=59).contains(&parsed.second) {
        return Err(String::from("Time second must be between 0 and 59."));
    }
    Ok(parsed)
}

/// Formats a selected time using the configured prompt time format.
pub(super) fn format_time(time: ParsedTime, format: &str) -> String {
    let (tokens, _) = parse_time_format(format).unwrap_or_else(|_| {
        parse_time_format("HH:mm:ss").expect("the built-in time format should be valid")
    });
    let mut output = String::new();
    for token in tokens {
        match token {
            TimeToken::Hour12(2) | TimeToken::Hour24(2) => {
                output.push_str(&format!("{:02}", time.hour))
            }
            TimeToken::Hour12(_) | TimeToken::Hour24(_) => output.push_str(&time.hour.to_string()),
            TimeToken::Minute(2) => output.push_str(&format!("{:02}", time.minute)),
            TimeToken::Minute(_) => output.push_str(&time.minute.to_string()),
            TimeToken::Second(2) => output.push_str(&format!("{:02}", time.second)),
            TimeToken::Second(_) => output.push_str(&time.second.to_string()),
            TimeToken::AmPm(2) => output.push_str(if time.is_pm { "PM" } else { "AM" }),
            TimeToken::AmPm(_) => output.push_str(if time.is_pm { "pm" } else { "am" }),
            TimeToken::Literal(value) => output.push_str(&value),
        }
    }
    output
}

/// Returns whether a time format uses a 12-hour hour token.
pub(super) fn time_format_uses_12_hour(format: &str) -> bool {
    parse_time_format(format)
        .map(|(_, uses_12_hour)| uses_12_hour)
        .unwrap_or(false)
}

/// Splits a date-time format into date, separator, and time portions.
pub(super) fn split_date_time_format(format: &str) -> Result<DateTimeFormatParts, String> {
    let format = format.trim();
    if format.is_empty() {
        return Err(String::from("Date-time format is required."));
    }

    let Some(time_start) = format
        .char_indices()
        .find(|(_, character)| matches!(character, 'h' | 'H' | 'm' | 's' | 'a'))
        .map(|(index, _)| index)
    else {
        return Err(String::from("Date-time format must include a time format."));
    };
    let separator_start = format[..time_start]
        .char_indices()
        .rev()
        .find(|(_, character)| matches!(character, 'Y' | 'M' | 'D'))
        .map(|(index, character)| index + character.len_utf8())
        .unwrap_or(time_start);

    let date_format = format[..separator_start].to_string();
    let separator = format[separator_start..time_start].to_string();
    let time_format = format[time_start..].to_string();
    validate_date_format(&date_format)?;
    parse_time_format(&time_format)?;
    if time_format
        .chars()
        .any(|character| matches!(character, 'Y' | 'M' | 'D'))
    {
        return Err(String::from(
            "Date-time format must place all date fields before time fields.",
        ));
    }
    Ok(DateTimeFormatParts {
        date_format,
        separator,
        time_format,
    })
}

/// Parses a complete date-time string using the configured date-time format.
pub(super) fn parse_date_time(value: &str, format: &str) -> Result<(), String> {
    let parts = split_date_time_format(format)?;
    let Some(separator_index) = value.find(&parts.separator) else {
        return Err(format!(
            "Value must match the expected date-time format: {format}."
        ));
    };
    let date_value = &value[..separator_index];
    let time_value = &value[separator_index + parts.separator.len()..];
    parse_date(date_value, &parts.date_format)?;
    parse_time(time_value, &parts.time_format)?;
    Ok(())
}

/// Parses and validates the custom date format token language.
fn parse_date_format(format: &str) -> Result<Vec<DateToken>, String> {
    if format.is_empty() {
        return Err(String::from("Date format is required."));
    }
    let mut tokens = Vec::new();
    let mut year_count = 0;
    let mut month_count = 0;
    let mut day_count = 0;
    let chars = format.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if matches!(current, 'Y' | 'M' | 'D') {
            let start = index;
            while index < chars.len() && chars[index] == current {
                index += 1;
            }
            let length = index - start;
            match current {
                'Y' if matches!(length, 2 | 4) => {
                    year_count += 1;
                    tokens.push(DateToken::Year(length));
                }
                'M' if matches!(length, 1 | 2) => {
                    month_count += 1;
                    tokens.push(DateToken::Month(length));
                }
                'D' if matches!(length, 1 | 2) => {
                    day_count += 1;
                    tokens.push(DateToken::Day(length));
                }
                'Y' => return Err(String::from("Year block must be YY or YYYY.")),
                'M' => return Err(String::from("Month block must be M or MM.")),
                'D' => return Err(String::from("Day block must be D or DD.")),
                _ => unreachable!(),
            }
        } else {
            let start = index;
            while index < chars.len() && !matches!(chars[index], 'Y' | 'M' | 'D') {
                index += 1;
            }
            tokens.push(DateToken::Literal(chars[start..index].iter().collect()));
        }
    }
    if year_count != 1 || month_count != 1 || day_count != 1 {
        return Err(String::from(
            "Date format must contain exactly one year, month, and day block.",
        ));
    }
    Ok(tokens)
}

/// Parses and validates the custom time format token language.
fn parse_time_format(format: &str) -> Result<(Vec<TimeToken>, bool), String> {
    if format.is_empty() {
        return Err(String::from("Time format is required."));
    }
    let mut tokens = Vec::new();
    let mut hour_12_count = 0;
    let mut hour_24_count = 0;
    let mut minute_count = 0;
    let mut second_count = 0;
    let mut am_pm_count = 0;
    let chars = format.chars().collect::<Vec<_>>();
    let mut index = 0;
    while index < chars.len() {
        let current = chars[index];
        if matches!(current, 'h' | 'H' | 'm' | 's' | 'a') {
            let start = index;
            while index < chars.len() && chars[index] == current {
                index += 1;
            }
            let length = index - start;
            match current {
                'h' if matches!(length, 1 | 2) => {
                    hour_12_count += 1;
                    tokens.push(TimeToken::Hour12(length));
                }
                'H' if matches!(length, 1 | 2) => {
                    hour_24_count += 1;
                    tokens.push(TimeToken::Hour24(length));
                }
                'm' if matches!(length, 1 | 2) => {
                    minute_count += 1;
                    tokens.push(TimeToken::Minute(length));
                }
                's' if matches!(length, 1 | 2) => {
                    second_count += 1;
                    tokens.push(TimeToken::Second(length));
                }
                'a' if matches!(length, 1 | 2) => {
                    am_pm_count += 1;
                    tokens.push(TimeToken::AmPm(length));
                }
                'h' => return Err(String::from("12-hour block must be h or hh.")),
                'H' => return Err(String::from("24-hour block must be H or HH.")),
                'm' => return Err(String::from("Minute block must be m or mm.")),
                's' => return Err(String::from("Second block must be s or ss.")),
                'a' => return Err(String::from("AM/PM block must be a or aa.")),
                _ => unreachable!(),
            }
        } else {
            let start = index;
            while index < chars.len() && !matches!(chars[index], 'h' | 'H' | 'm' | 's' | 'a') {
                index += 1;
            }
            tokens.push(TimeToken::Literal(chars[start..index].iter().collect()));
        }
    }
    if hour_12_count + hour_24_count != 1 || minute_count != 1 || second_count > 1 {
        return Err(String::from(
            "Time format must contain exactly one hour and minute block, and at most one second block.",
        ));
    }
    if hour_12_count == 1 && am_pm_count != 1 {
        return Err(String::from(
            "12-hour time formats must contain exactly one AM/PM block.",
        ));
    }
    if hour_24_count == 1 && am_pm_count != 0 {
        return Err(String::from(
            "24-hour time formats cannot contain an AM/PM block.",
        ));
    }
    Ok((tokens, hour_12_count == 1))
}

/// Converts a civil calendar date into a day count relative to the Unix epoch.
fn days_from_civil(year: i32, month: i32, day: i32) -> i64 {
    let year = year as i64 - i64::from(month <= 2);
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = month as i64;
    let month_prime = month + if month > 2 { -3 } else { 9 };
    let day_of_year = (153 * month_prime + 2) / 5 + day as i64 - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Converts a Unix-epoch-relative day count back into a civil calendar date.
fn civil_from_days(days: i64) -> (i32, i32, i32) {
    let days = days + 719_468;
    let era = if days >= 0 { days } else { days - 146_096 } / 146_097;
    let day_of_era = days - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = month_prime + if month_prime < 10 { 3 } else { -9 };
    let year = year + i64::from(month <= 2);
    (year as i32, month as i32, day as i32)
}

#[cfg(test)]
mod tests {
    use super::{
        DateReference, resolve_beginning_of_week_date, resolve_end_of_week_date,
        resolve_today_date, resolve_tomorrow_date, resolve_yesterday_date,
    };

    /// Confirms `today` resolves from the provided reference date.
    #[test]
    fn resolve_today_date_uses_reference_date() {
        /*
         * The scheduled-run implementation will need smart values to resolve
         * from the intended execution date rather than wall-clock "now", so
         * this test pins the input date and checks the simple offset cases.
         */
        let reference = DateReference::new(2026, 6, 3);

        assert_eq!(
            resolve_today_date(reference, "YYYY-MM-DD"),
            "2026-06-03",
            "Today should resolve to the provided reference date."
        );
    }

    /// Confirms `tomorrow` resolves from the provided reference date.
    #[test]
    fn resolve_tomorrow_date_uses_reference_date() {
        let reference = DateReference::new(2026, 6, 3);

        assert_eq!(
            resolve_tomorrow_date(reference, "YYYY-MM-DD"),
            "2026-06-04",
            "Tomorrow should resolve one day after the provided reference date."
        );
    }

    /// Confirms `yesterday` resolves from the provided reference date.
    #[test]
    fn resolve_yesterday_date_uses_reference_date() {
        let reference = DateReference::new(2026, 6, 3);

        assert_eq!(
            resolve_yesterday_date(reference, "YYYY-MM-DD"),
            "2026-06-02",
            "Yesterday should resolve one day before the provided reference date."
        );
    }

    /// Confirms `beginning_of_week` resolves from the provided reference date.
    #[test]
    fn resolve_beginning_of_week_date_uses_reference_date() {
        /*
         * These values are the most likely to drift if the implementation falls
         * back to the current clock, because missed runs may be replayed later.
         */
        let reference = DateReference::new(2026, 6, 3);

        assert_eq!(
            resolve_beginning_of_week_date(reference, "YYYY-MM-DD"),
            "2026-05-31",
            "Beginning of week should resolve to the Sunday at the start of the reference week."
        );
    }

    /// Confirms `end_of_week` resolves from the provided reference date.
    #[test]
    fn resolve_end_of_week_date_uses_reference_date() {
        let reference = DateReference::new(2026, 6, 3);

        assert_eq!(
            resolve_end_of_week_date(reference, "YYYY-MM-DD"),
            "2026-06-06",
            "End of week should resolve to the Saturday at the end of the reference week."
        );
    }
}

/// Recursively parses date tokens so one-character D/M tokens can consume one or two digits.
fn parse_date_tokens(
    tokens: &[DateToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: ParsedDate,
) -> Option<ParsedDate> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }
    match &tokens[token_index] {
        DateToken::Literal(literal) => value[value_index..]
            .starts_with(literal)
            .then(|| {
                parse_date_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    value_index + literal.len(),
                    parsed,
                )
            })
            .flatten(),
        DateToken::Year(length) => {
            parse_fixed_digits(value, value_index, *length).and_then(|(raw, next)| {
                let year = if *length == 2 { 2000 + raw } else { raw };
                parse_date_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { year, ..parsed },
                )
            })
        }
        DateToken::Month(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(month, next)| {
                parse_date_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { month, ..parsed },
                )
            }),
        DateToken::Day(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(day, next)| {
                parse_date_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { day, ..parsed },
                )
            }),
    }
}

/// Recursively parses time tokens so one-character tokens can consume one or two digits.
fn parse_time_tokens(
    tokens: &[TimeToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: ParsedTime,
) -> Option<ParsedTime> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }
    match &tokens[token_index] {
        TimeToken::Literal(literal) => value[value_index..]
            .starts_with(literal)
            .then(|| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    value_index + literal.len(),
                    parsed,
                )
            })
            .flatten(),
        TimeToken::AmPm(length) => {
            parse_am_pm(value, value_index, *length).and_then(|(is_pm, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime { is_pm, ..parsed },
                )
            })
        }
        TimeToken::Hour12(length) | TimeToken::Hour24(length) => {
            parse_variable_digits(value, value_index, *length)
                .into_iter()
                .find_map(|(hour, next)| {
                    parse_time_tokens(
                        tokens,
                        value,
                        token_index + 1,
                        next,
                        ParsedTime { hour, ..parsed },
                    )
                })
        }
        TimeToken::Minute(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(minute, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime { minute, ..parsed },
                )
            }),
        TimeToken::Second(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(second, next)| {
                parse_time_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime { second, ..parsed },
                )
            }),
    }
}

/// Parses an AM/PM marker from a time string.
fn parse_am_pm(value: &str, start: usize, token_length: usize) -> Option<(bool, usize)> {
    let remaining = value.get(start..)?;
    let markers = if token_length == 2 {
        [("AM", false), ("PM", true)]
    } else {
        [("am", false), ("pm", true)]
    };
    markers
        .into_iter()
        .find(|(marker, _)| remaining.starts_with(marker))
        .map(|(marker, is_pm)| (is_pm, start + marker.len()))
}

/// Parses an exact-width numeric field.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for single-character tokens.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

/// Returns the number of days in one month for Gregorian date validation.
fn days_in_month(year: i32, month: i32) -> i32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if is_leap_year(year) => 29,
        2 => 28,
        _ => 0,
    }
}

/// Returns whether a Gregorian year is a leap year.
fn is_leap_year(year: i32) -> bool {
    (year % 4 == 0 && year % 100 != 0) || year % 400 == 0
}
