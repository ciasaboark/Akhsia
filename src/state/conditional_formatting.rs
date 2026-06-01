use super::value_formatting::ValueV1;

/// Condition used to decide whether a report cell should receive conditional formatting.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum CellConditionV1 {
    /// Matches empty values.
    IsBlank,
    /// Matches non-empty values.
    IsNotBlank,
    /// Matches text values containing the supplied substring.
    TextContains(String),
    /// Matches numeric values greater than the supplied threshold.
    NumberGreaterThan(f64),
    /// Matches numeric values less than the supplied threshold.
    NumberLessThan(f64),
    /// Matches numeric values exactly equal to the supplied value.
    NumberEqualTo(f64),
}

/// Sparse report cell style that can be layered with conditional formatting rules.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct CellStyleV1 {
    /// Optional text color override.
    pub(crate) text_color: Option<String>,
    /// Optional cell background color override.
    pub(crate) background_color: Option<String>,
    /// Optional bold text override.
    pub(crate) bold: Option<bool>,
}

/// Conditional formatting rule that applies a sparse style when its condition matches.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ConditionalFormatRuleV1 {
    /// Condition that decides whether this rule applies.
    pub(crate) condition: CellConditionV1,
    /// Style overlay to merge when the condition applies.
    pub(crate) style: CellStyleV1,
}

/// Returns whether a report-display value satisfies a conditional-format condition.
pub(crate) fn condition_matches(condition: &CellConditionV1, value: &ValueV1) -> bool {
    match condition {
        CellConditionV1::IsBlank => match value {
            ValueV1::Null => true,
            ValueV1::Text(text) => text.is_empty(),
            _ => false,
        },
        CellConditionV1::IsNotBlank => !condition_matches(&CellConditionV1::IsBlank, value),
        CellConditionV1::TextContains(needle) => {
            matches!(value, ValueV1::Text(text) if text.contains(needle))
        }
        CellConditionV1::NumberGreaterThan(expected) => {
            matches!(value, ValueV1::Number(actual) if actual > expected)
        }
        CellConditionV1::NumberLessThan(expected) => {
            matches!(value, ValueV1::Number(actual) if actual < expected)
        }
        CellConditionV1::NumberEqualTo(expected) => {
            matches!(value, ValueV1::Number(actual) if actual == expected)
        }
    }
}

/// Merges a sparse overlay cell style over a base style.
pub(crate) fn merge_cell_style(base: &CellStyleV1, overlay: &CellStyleV1) -> CellStyleV1 {
    CellStyleV1 {
        text_color: overlay
            .text_color
            .clone()
            .or_else(|| base.text_color.clone()),
        background_color: overlay
            .background_color
            .clone()
            .or_else(|| base.background_color.clone()),
        bold: overlay.bold.or(base.bold),
    }
}

/// Applies matching conditional formatting rules over a base cell style in order.
pub(crate) fn apply_conditional_format_rules(
    value: &ValueV1,
    base: &CellStyleV1,
    rules: &[ConditionalFormatRuleV1],
) -> CellStyleV1 {
    let mut style = base.clone();

    for rule in rules {
        if condition_matches(&rule.condition, value) {
            style = merge_cell_style(&style, &rule.style);
        }
    }

    style
}

#[cfg(test)]
mod tests {
    use super::{
        CellConditionV1, CellStyleV1, ConditionalFormatRuleV1, apply_conditional_format_rules,
        condition_matches, merge_cell_style,
    };
    use crate::state::value_formatting::ValueV1;

    #[test]
    fn condition_matches_blank_and_not_blank_values() {
        /*
         * Blank matching treats null and empty text as the same display state.
         * Non-empty text is deliberately not blank, even if other formatting
         * layers might later trim or style the value.
         */
        assert!(condition_matches(&CellConditionV1::IsBlank, &ValueV1::Null));
        assert!(condition_matches(
            &CellConditionV1::IsBlank,
            &ValueV1::Text(String::new()),
        ));
        assert!(!condition_matches(
            &CellConditionV1::IsBlank,
            &ValueV1::Text("x".to_string()),
        ));
        assert!(condition_matches(
            &CellConditionV1::IsNotBlank,
            &ValueV1::Text("x".to_string()),
        ));
        assert!(!condition_matches(
            &CellConditionV1::IsNotBlank,
            &ValueV1::Null,
        ));
    }

    #[test]
    fn condition_matches_text_contains_and_numeric_comparisons() {
        /*
         * Text and numeric conditions should only apply to values of their own
         * kind. This prevents a text value like "6" from accidentally passing a
         * numeric comparison intended for real numbers.
         */
        assert!(condition_matches(
            &CellConditionV1::TextContains("ell".to_string()),
            &ValueV1::Text("hello".to_string()),
        ));
        assert!(!condition_matches(
            &CellConditionV1::TextContains("ell".to_string()),
            &ValueV1::Text("world".to_string()),
        ));
        assert!(condition_matches(
            &CellConditionV1::NumberGreaterThan(5.0),
            &ValueV1::Number(6.0),
        ));
        assert!(condition_matches(
            &CellConditionV1::NumberLessThan(5.0),
            &ValueV1::Number(4.0),
        ));
        assert!(condition_matches(
            &CellConditionV1::NumberEqualTo(5.0),
            &ValueV1::Number(5.0),
        ));
        assert!(!condition_matches(
            &CellConditionV1::NumberGreaterThan(5.0),
            &ValueV1::Text("6".to_string()),
        ));
    }

    #[test]
    fn merge_cell_style_uses_overlay_values_when_present() {
        let base = CellStyleV1 {
            text_color: Some("black".to_string()),
            background_color: None,
            bold: Some(false),
        };
        let overlay = CellStyleV1 {
            text_color: None,
            background_color: Some("yellow".to_string()),
            bold: Some(true),
        };

        /*
         * A sparse overlay should only replace fields that it explicitly sets.
         * This keeps unrelated base styling intact when one conditional rule
         * changes only a background or font weight.
         */
        let merged = merge_cell_style(&base, &overlay);

        assert_eq!(merged.text_color, Some("black".to_string()));
        assert_eq!(merged.background_color, Some("yellow".to_string()));
        assert_eq!(merged.bold, Some(true));
    }

    #[test]
    fn apply_conditional_format_rules_merges_matching_rules_in_order() {
        let base = CellStyleV1 {
            text_color: Some("black".to_string()),
            background_color: None,
            bold: None,
        };
        let rules = vec![
            ConditionalFormatRuleV1 {
                condition: CellConditionV1::TextContains("ell".to_string()),
                style: CellStyleV1 {
                    text_color: None,
                    background_color: Some("yellow".to_string()),
                    bold: None,
                },
            },
            ConditionalFormatRuleV1 {
                condition: CellConditionV1::TextContains("ell".to_string()),
                style: CellStyleV1 {
                    text_color: Some("red".to_string()),
                    background_color: None,
                    bold: None,
                },
            },
            ConditionalFormatRuleV1 {
                condition: CellConditionV1::TextContains("missing".to_string()),
                style: CellStyleV1 {
                    text_color: None,
                    background_color: None,
                    bold: Some(true),
                },
            },
        ];

        /*
         * Rules are ordered overlays. Later matching rules can override earlier
         * values, while nonmatching rules must not leak style fields into the
         * result.
         */
        let result =
            apply_conditional_format_rules(&ValueV1::Text("hello".to_string()), &base, &rules);

        assert_eq!(result.text_color, Some("red".to_string()));
        assert_eq!(result.background_color, Some("yellow".to_string()));
        assert_eq!(result.bold, None);
    }
}
