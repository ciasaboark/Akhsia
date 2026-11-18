use crate::state::{PromptDateDefaultKind, PromptDateTimeConfig};

use super::date::{parse_date_with_format, validate_date_format};
use super::time::{parse_time_with_format, validate_time_format};
use super::{PromptValidationIssue, issue};

/// Validates date-time prompt configuration.
pub(super) fn validate(config: &PromptDateTimeConfig) -> Vec<PromptValidationIssue> {
    let mut issues = Vec::new();
    let parts = match split_date_time_format(&config.date_time_format) {
        Ok(parts) => parts,
        Err(error) => {
            issues.push(issue(error));
            return issues;
        }
    };

    if config.date_default_kind == PromptDateDefaultKind::TypeIn
        && let Some(default_date) = config.default_date.as_deref().map(str::trim)
        && !default_date.is_empty()
        && let Err(error) = parse_date_with_format(default_date, &parts.date_format)
    {
        issues.push(issue(error));
    }
    if let Some(default_time) = config.default_time.as_deref().map(str::trim)
        && !default_time.is_empty()
        && let Err(error) = parse_time_with_format(default_time, &parts.time_format)
    {
        issues.push(issue(error));
    }

    issues
}

/// Splits and validates a date-time format into date and time portions.
pub(crate) fn split_date_time_format(format: &str) -> Result<DateTimeFormatParts, String> {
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
    let time_format = format[time_start..].to_string();
    if date_format.is_empty() {
        return Err(String::from(
            "Date-time format must include a date format before the time format.",
        ));
    }
    if time_format
        .chars()
        .any(|character| matches!(character, 'Y' | 'M' | 'D'))
    {
        return Err(String::from(
            "Date-time format must place all date fields before time fields.",
        ));
    }
    validate_date_format(&date_format)?;
    validate_time_format(&time_format)?;
    Ok(DateTimeFormatParts {
        date_format,
        separator: format[separator_start..time_start].to_string(),
        time_format,
    })
}

/// Stores validated date-time format pieces.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct DateTimeFormatParts {
    /// Literal text separating date and time, preserved during scheduled resolution.
    pub(crate) separator: String,
    /// Date portion of the date-time format.
    pub(crate) date_format: String,
    /// Time portion of the date-time format.
    pub(crate) time_format: String,
}

#[cfg(test)]
mod tests {
    use crate::state::{PromptDateDefaultKind, PromptDateTimeConfig};

    use super::{split_date_time_format, validate};

    /// Checks that date-time formats must include valid date and time portions.
    #[test]
    fn date_time_prompt_rejects_invalid_format_text() {
        /*
         * The runtime selector uses separate date and time controls.  The
         * stored format has to be splittable before we can safely show it.
         */
        assert!(split_date_time_format("YYYY-MM-DD HH:mm:ss").is_ok());
        assert!(split_date_time_format("HH:mm:ss YYYY-MM-DD").is_err());
    }

    /// Checks typed date/time defaults inside a date-time prompt.
    #[test]
    fn date_time_prompt_rejects_invalid_typed_defaults() {
        /*
         * Either side of the date-time default can be malformed if the report
         * JSON was edited by hand, so both halves need to be validated.
         */
        let config = PromptDateTimeConfig {
            date_default_kind: PromptDateDefaultKind::TypeIn,
            default_date: Some(String::from("2026-02-30")),
            default_time: Some(String::from("99:00:00")),
            date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
        };
        assert!(validate(&config).len() >= 2);
    }
}
