use crate::state::PromptNumberConfig;

use super::{PromptValidationIssue, issue};

/// Validates number prompt configuration.
pub(super) fn validate(config: &PromptNumberConfig) -> Vec<PromptValidationIssue> {
    let mut issues = Vec::new();
    let default_value = parse_optional_number(
        config.default_value.as_deref(),
        "Default value",
        &mut issues,
    );
    let min_value =
        parse_optional_number(config.min_value.as_deref(), "Minimum value", &mut issues);
    let max_value =
        parse_optional_number(config.max_value.as_deref(), "Maximum value", &mut issues);

    if let (Some(min), Some(max)) = (min_value, max_value)
        && min > max
    {
        issues.push(issue("Minimum value cannot be greater than maximum value."));
    }
    if let (Some(default), Some(min)) = (default_value, min_value)
        && default < min
    {
        issues.push(issue("Default value is less than the minimum value."));
    }
    if let (Some(default), Some(max)) = (default_value, max_value)
        && default > max
    {
        issues.push(issue("Default value is greater than the maximum value."));
    }

    issues
}

/// Parses an optional number field and appends a validation issue if it is malformed.
fn parse_optional_number(
    value: Option<&str>,
    label: &str,
    issues: &mut Vec<PromptValidationIssue>,
) -> Option<f64> {
    let value = value?.trim();
    if value.is_empty() {
        return None;
    }
    match value.parse::<f64>() {
        Ok(parsed) if parsed.is_finite() => Some(parsed),
        _ => {
            issues.push(issue(format!("{label} must be a finite number.")));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::state::PromptNumberConfig;

    use super::validate;

    /// Checks that numeric fields must parse and maintain sane bounds.
    #[test]
    fn number_prompt_rejects_non_numeric_defaults_and_bad_bounds() {
        /*
         * External JSON edits can turn any numeric setting into arbitrary
         * text.  Runtime prompting should fail with a fixable prompt error,
         * not panic or show an unsatisfiable input.
         */
        let config = PromptNumberConfig {
            default_value: Some(String::from("abc")),
            min_value: Some(String::from("10")),
            max_value: Some(String::from("1")),
        };
        assert!(validate(&config).len() >= 2);
    }
}
