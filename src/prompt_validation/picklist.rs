use crate::state::PromptPredefinedValuesConfig;

use super::{PromptValidationIssue, issue};

/// Validates predefined-values prompt configuration.
pub(super) fn validate(config: &PromptPredefinedValuesConfig) -> Vec<PromptValidationIssue> {
    let has_value = config.values.iter().any(|value| !value.trim().is_empty());
    if has_value {
        Vec::new()
    } else {
        vec![issue("Picklist prompts must define at least one value.")]
    }
}

#[cfg(test)]
mod tests {
    use crate::state::PromptPredefinedValuesConfig;

    use super::validate;

    /// Checks that picklists remain usable after external file edits.
    #[test]
    fn picklist_prompt_rejects_empty_or_blank_value_lists() {
        /*
         * The prompt window cannot offer a dropdown with no usable values.
         * Blank-only lists are treated as empty because the editor cleans them.
         */
        let config = PromptPredefinedValuesConfig {
            values: vec![String::new(), String::from("   ")],
        };
        assert!(!validate(&config).is_empty());
    }
}
