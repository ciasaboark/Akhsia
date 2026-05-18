use crate::state::PromptStringConfig;

use super::{PromptValidationIssue, issue};

/// Validates string prompt configuration.
pub(super) fn validate(config: &PromptStringConfig) -> Vec<PromptValidationIssue> {
    let mut issues = Vec::new();

    if let (Some(min), Some(max)) = (config.min_length, config.max_length)
        && min > max
    {
        issues.push(issue(
            "Minimum length cannot be greater than maximum length.",
        ));
    }

    if let Some(default_value) = config.default_value.as_deref() {
        let length = default_value.chars().count() as u32;
        if config.min_length.is_some_and(|min| length < min) {
            issues.push(issue("Default value is shorter than the minimum length."));
        }
        if config.max_length.is_some_and(|max| length > max) {
            issues.push(issue("Default value is longer than the maximum length."));
        }
    }

    issues
}

#[cfg(test)]
mod tests {
    use crate::state::PromptStringConfig;

    use super::validate;

    /// Checks that min/max string constraints are internally coherent.
    #[test]
    fn string_prompt_rejects_impossible_length_bounds() {
        /*
         * Reports can be edited outside Akhsia.  A max value below min would
         * make the runtime prompt impossible to satisfy, so it must be flagged
         * before the prompt window opens.
         */
        let config = PromptStringConfig {
            min_length: Some(10),
            max_length: Some(5),
            ..Default::default()
        };
        assert!(!validate(&config).is_empty());
    }
}
