use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::PromptDateTimeConfig;

use super::{PromptValidationIssue, issue, typed_default_issue};

/// Validates date-time prompt configuration.
pub(super) fn validate(config: &PromptDateTimeConfig) -> Vec<PromptValidationIssue> {
    let format = match PromptFormat::new(PromptFormatKind::DateTime, &config.date_time_format) {
        Ok(format) => format,
        Err(error) => return vec![issue(error)],
    };
    let (date_format, time_format) = format.date_and_time();
    let default_date = config.default_date.as_deref().filter(|_| config.date_default_kind.uses_typed_value());
    typed_default_issue(&date_format, default_date)
        .into_iter()
        .chain(typed_default_issue(&time_format, config.default_time.as_deref()))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PromptDateDefaultKind;

    /// Either default can be wrong if the report was edited by hand.
    #[test]
    fn both_typed_defaults_are_checked() {
        let config = |date: &str, time: &str| PromptDateTimeConfig {
            date_default_kind: PromptDateDefaultKind::TypeIn,
            default_date: Some(date.into()),
            default_time: Some(time.into()),
            date_time_format: String::from("YYYY-MM-DD HH:mm:ss"),
        };
        assert_eq!(validate(&config("2026-02-28", "09:00:00")).len(), 0);
        assert_eq!(validate(&config("2026-02-30", "99:00:00")).len(), 2);
    }
}
