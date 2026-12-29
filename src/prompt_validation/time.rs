use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::PromptTimeConfig;

use super::{PromptValidationIssue, issue, typed_default_issue};

/// Validates time prompt configuration.
pub(super) fn validate(config: &PromptTimeConfig) -> Vec<PromptValidationIssue> {
    match PromptFormat::new(PromptFormatKind::Time, &config.time_format) {
        Err(error) => vec![issue(error)],
        Ok(format) => typed_default_issue(&format, config.default_value.as_deref()).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_format_and_a_typed_default_are_checked() {
        for (default, format, issues) in [
            (Some("3:20 pm"), "h:mm A", 0),
            (None, "HH:mm:ss", 0),
            (Some("25:00"), "HH:mm", 1),
            (None, "YYYY", 1),
        ] {
            let config = PromptTimeConfig { default_value: default.map(String::from), time_format: format.into() };
            assert_eq!(validate(&config).len(), issues, "{default:?} {format}");
        }
    }
}
