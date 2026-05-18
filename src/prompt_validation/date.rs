use crate::state::{PromptDateConfig, PromptDateDefaultKind};

use super::{PromptValidationIssue, issue};

/// Validates date prompt configuration.
pub(super) fn validate(config: &PromptDateConfig) -> Vec<PromptValidationIssue> {
    let mut issues = Vec::new();
    if let Err(error) = validate_date_format(&config.date_format) {
        issues.push(issue(error));
        return issues;
    }
    if config.default_kind == PromptDateDefaultKind::TypeIn
        && let Some(default_value) = config.default_value.as_deref().map(str::trim)
        && !default_value.is_empty()
        && let Err(error) = parse_date_with_format(default_value, &config.date_format)
    {
        issues.push(issue(error));
    }
    issues
}

/// Validates the date-format token language used by date prompts.
pub(crate) fn validate_date_format(format: &str) -> Result<(), String> {
    parse_date_format(format).map(|_| ())
}

/// Parses a date according to a validated prompt date format.
pub(crate) fn parse_date_with_format(value: &str, format: &str) -> Result<(), String> {
    let tokens = parse_date_format(format)?;
    let parsed = parse_tokens(&tokens, value, 0, 0, ParsedDate::default())
        .ok_or_else(|| format!("Default value must match the date format {format}."))?;
    if parsed.month < 1 || parsed.month > 12 {
        return Err(String::from("Default value month is out of range."));
    }
    if parsed.day < 1 || parsed.day > days_in_month(parsed.year, parsed.month) {
        return Err(String::from("Default value day is out of range."));
    }
    Ok(())
}

/// Represents one parsed date-format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum DateFormatToken {
    /// Year token using either `YY` or `YYYY`.
    Year(usize),
    /// Month token using either `M` or `MM`.
    Month(usize),
    /// Day token using either `D` or `DD`.
    Day(usize),
    /// Literal separator text.
    Literal(String),
}

/// Parsed date accumulator.
#[derive(Clone, Copy, Debug, Default)]
struct ParsedDate {
    year: i32,
    month: i32,
    day: i32,
}

/// Parses and validates a date format.
fn parse_date_format(format: &str) -> Result<Vec<DateFormatToken>, String> {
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
                    tokens.push(DateFormatToken::Year(length));
                }
                'M' if matches!(length, 1 | 2) => {
                    month_count += 1;
                    tokens.push(DateFormatToken::Month(length));
                }
                'D' if matches!(length, 1 | 2) => {
                    day_count += 1;
                    tokens.push(DateFormatToken::Day(length));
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
            tokens.push(DateFormatToken::Literal(
                chars[start..index].iter().collect(),
            ));
        }
    }
    if year_count != 1 || month_count != 1 || day_count != 1 {
        return Err(String::from(
            "Date format must contain exactly one year, month, and day block.",
        ));
    }
    Ok(tokens)
}

/// Recursively parses date tokens so one-character D/M tokens can consume one or two digits.
fn parse_tokens(
    tokens: &[DateFormatToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: ParsedDate,
) -> Option<ParsedDate> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }
    match &tokens[token_index] {
        DateFormatToken::Literal(literal) => value[value_index..]
            .starts_with(literal)
            .then(|| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    value_index + literal.len(),
                    parsed,
                )
            })
            .flatten(),
        DateFormatToken::Year(length) => {
            parse_fixed_digits(value, value_index, *length).and_then(|(raw, next)| {
                let year = if *length == 2 { 2000 + raw } else { raw };
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { year, ..parsed },
                )
            })
        }
        DateFormatToken::Month(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(month, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { month, ..parsed },
                )
            }),
        DateFormatToken::Day(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(day, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedDate { day, ..parsed },
                )
            }),
    }
}

/// Parses an exact-width numeric date field.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for single-character date tokens.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

/// Returns the number of days in a Gregorian month.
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

#[cfg(test)]
mod tests {
    use crate::state::{PromptDateConfig, PromptDateDefaultKind};

    use super::{parse_date_with_format, validate, validate_date_format};

    /// Checks the date format token validator used by prompt runtime validation.
    #[test]
    fn date_prompt_rejects_invalid_format_text() {
        /*
         * The .akh file can be edited by hand.  Bad format strings should be
         * reported as prompt configuration errors before we try to format or
         * parse runtime values.
         */
        assert!(validate_date_format("YYYY-MM-DD").is_ok());
        assert!(validate_date_format("YYYY-MM-DD-DD").is_err());
    }

    /// Checks typed date defaults against the configured format and calendar bounds.
    #[test]
    fn date_prompt_rejects_invalid_typed_defaults() {
        /*
         * A default that cannot be parsed would make the prompt window start in
         * a confusing invalid state, so we mark the prompt itself invalid.
         */
        let config = PromptDateConfig {
            default_kind: PromptDateDefaultKind::TypeIn,
            default_value: Some(String::from("2026-02-30")),
            date_format: String::from("YYYY-MM-DD"),
        };
        assert!(!validate(&config).is_empty());
        assert!(parse_date_with_format("2026-05-16", "YYYY-MM-DD").is_ok());
    }
}
