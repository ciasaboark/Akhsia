use crate::state::PromptTimeConfig;

use super::{PromptValidationIssue, issue};

/// Validates time prompt configuration.
pub(super) fn validate(config: &PromptTimeConfig) -> Vec<PromptValidationIssue> {
    let mut issues = Vec::new();
    if let Err(error) = validate_time_format(&config.time_format) {
        issues.push(issue(error));
        return issues;
    }
    if let Some(default_value) = config.default_value.as_deref().map(str::trim)
        && !default_value.is_empty()
        && let Err(error) = parse_time_with_format(default_value, &config.time_format)
    {
        issues.push(issue(error));
    }
    issues
}

/// Validates the time-format token language used by time prompts.
pub(crate) fn validate_time_format(format: &str) -> Result<(), String> {
    parse_time_format(format).map(|_| ())
}

/// Parses a time according to a validated prompt time format.
pub(crate) fn parse_time_with_format(value: &str, format: &str) -> Result<(), String> {
    let (tokens, uses_12_hour) = parse_time_format(format)?;
    let parsed = parse_tokens(&tokens, value, 0, 0, ParsedTime::default())
        .ok_or_else(|| format!("Default value must match the time format {format}."))?;
    if uses_12_hour && !(1..=12).contains(&parsed.hour) {
        return Err(String::from("Default value hour must be between 1 and 12."));
    }
    if !uses_12_hour && !(0..=23).contains(&parsed.hour) {
        return Err(String::from("Default value hour must be between 0 and 23."));
    }
    if !(0..=59).contains(&parsed.minute) {
        return Err(String::from(
            "Default value minute must be between 0 and 59.",
        ));
    }
    if !(0..=59).contains(&parsed.second) {
        return Err(String::from(
            "Default value second must be between 0 and 59.",
        ));
    }
    Ok(())
}

/// Represents one parsed time-format token.
#[derive(Clone, Debug, PartialEq, Eq)]
enum TimeFormatToken {
    Hour12(usize),
    Hour24(usize),
    Minute(usize),
    Second(usize),
    AmPm(usize),
    Literal(String),
}

/// Parsed time accumulator.
#[derive(Clone, Copy, Debug, Default)]
struct ParsedTime {
    hour: i32,
    minute: i32,
    second: i32,
    _is_pm: bool,
}

/// Parses and validates a time format.
fn parse_time_format(format: &str) -> Result<(Vec<TimeFormatToken>, bool), String> {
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
                    tokens.push(TimeFormatToken::Hour12(length));
                }
                'H' if matches!(length, 1 | 2) => {
                    hour_24_count += 1;
                    tokens.push(TimeFormatToken::Hour24(length));
                }
                'm' if matches!(length, 1 | 2) => {
                    minute_count += 1;
                    tokens.push(TimeFormatToken::Minute(length));
                }
                's' if matches!(length, 1 | 2) => {
                    second_count += 1;
                    tokens.push(TimeFormatToken::Second(length));
                }
                'a' if matches!(length, 1 | 2) => {
                    am_pm_count += 1;
                    tokens.push(TimeFormatToken::AmPm(length));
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
            tokens.push(TimeFormatToken::Literal(
                chars[start..index].iter().collect(),
            ));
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

/// Recursively parses time tokens so single-character tokens can consume one or two digits.
fn parse_tokens(
    tokens: &[TimeFormatToken],
    value: &str,
    token_index: usize,
    value_index: usize,
    parsed: ParsedTime,
) -> Option<ParsedTime> {
    if token_index == tokens.len() {
        return (value_index == value.len()).then_some(parsed);
    }
    match &tokens[token_index] {
        TimeFormatToken::Literal(literal) => value[value_index..]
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
        TimeFormatToken::AmPm(length) => {
            parse_am_pm(value, value_index, *length).and_then(|(is_pm, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime {
                        _is_pm: is_pm,
                        ..parsed
                    },
                )
            })
        }
        TimeFormatToken::Hour12(length) | TimeFormatToken::Hour24(length) => {
            parse_variable_digits(value, value_index, *length)
                .into_iter()
                .find_map(|(hour, next)| {
                    parse_tokens(
                        tokens,
                        value,
                        token_index + 1,
                        next,
                        ParsedTime { hour, ..parsed },
                    )
                })
        }
        TimeFormatToken::Minute(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(minute, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime { minute, ..parsed },
                )
            }),
        TimeFormatToken::Second(length) => parse_variable_digits(value, value_index, *length)
            .into_iter()
            .find_map(|(second, next)| {
                parse_tokens(
                    tokens,
                    value,
                    token_index + 1,
                    next,
                    ParsedTime { second, ..parsed },
                )
            }),
    }
}

/// Parses an AM/PM marker.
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

/// Parses an exact-width numeric time field.
fn parse_fixed_digits(value: &str, start: usize, length: usize) -> Option<(i32, usize)> {
    let end = start.checked_add(length)?;
    let slice = value.get(start..end)?;
    slice
        .chars()
        .all(|character| character.is_ascii_digit())
        .then(|| slice.parse::<i32>().ok().map(|parsed| (parsed, end)))
        .flatten()
}

/// Parses one or two digits for single-character time tokens.
fn parse_variable_digits(value: &str, start: usize, token_length: usize) -> Vec<(i32, usize)> {
    if token_length == 2 {
        return parse_fixed_digits(value, start, 2).into_iter().collect();
    }
    [2, 1]
        .into_iter()
        .filter_map(|length| parse_fixed_digits(value, start, length))
        .collect()
}

#[cfg(test)]
mod tests {
    use crate::state::PromptTimeConfig;

    use super::{validate, validate_time_format};

    /// Checks time format validation before runtime prompt display.
    #[test]
    fn time_prompt_rejects_invalid_format_text() {
        /*
         * The AM/PM token is part of the prompt format language.  This catches
         * duplicated blocks and 12-hour formats without an AM/PM marker.
         */
        assert!(validate_time_format("HH:mm:ss").is_ok());
        assert!(validate_time_format("h:mm:ss aa").is_ok());
        assert!(validate_time_format("hh:mm:mm aa").is_err());
        assert!(validate_time_format("h:mm:ss").is_err());
    }

    /// Checks typed time defaults against the configured format and clock bounds.
    #[test]
    fn time_prompt_rejects_invalid_typed_defaults() {
        /*
         * A malformed default should be reported through prompt validation so
         * the user can fix the prompt definition in Manage Prompts.
         */
        let config = PromptTimeConfig {
            default_value: Some(String::from("25:00:00")),
            time_format: String::from("HH:mm:ss"),
        };
        assert!(!validate(&config).is_empty());
    }
}
