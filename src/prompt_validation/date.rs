use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::PromptDateConfig;

use super::{PromptValidationIssue, issue, typed_default_issue};

/// Validates date prompt configuration.
pub(super) fn validate(config: &PromptDateConfig) -> Vec<PromptValidationIssue> {
    match PromptFormat::new(PromptFormatKind::Date, &config.date_format) {
        Err(error) => vec![issue(error)],
        Ok(_) if !config.default_kind.uses_typed_value() => Vec::new(),
        Ok(format) => typed_default_issue(&format, config.default_value.as_deref()).into_iter().collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::PromptDateDefaultKind;

    #[test]
    fn the_format_and_a_typed_default_are_checked() {
        for (default_kind, default, format, issues) in [
            (PromptDateDefaultKind::TypeIn, Some("2026-05-16"), "YYYY-MM-DD", 0),
            (PromptDateDefaultKind::TypeIn, Some("  "), "YYYY-MM-DD", 0),
            (PromptDateDefaultKind::TypeIn, Some("Jan"), "MMM", 0),
            (PromptDateDefaultKind::TypeIn, Some("2026-02-30"), "YYYY-MM-DD", 1),
            (PromptDateDefaultKind::Today, Some("2026-02-30"), "YYYY-MM-DD", 0),
            (PromptDateDefaultKind::TypeIn, None, "HH:mm", 1),
        ] {
            let config = PromptDateConfig { default_kind, default_value: default.map(String::from), date_format: format.into() };
            assert_eq!(validate(&config).len(), issues, "{default:?} {format}");
        }
    }
}
