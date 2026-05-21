use std::collections::{HashMap, HashSet};

use crate::state::{QueryPart, ReportDefinition};

use super::{PromptValidationReport, PromptValidationStatus, validate_prompt};

/// Describes a prompt-related problem that blocks query execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromptExecutionBlocker {
    /// The query references a prompt variable that is not defined on the report.
    MissingPrompt { variable_name: String },
    /// The query references a prompt whose configuration is invalid.
    InvalidPrompt {
        variable_name: String,
        messages: Vec<String>,
    },
}

impl PromptExecutionBlocker {
    /// Returns the user-facing overlay message for this blocker.
    pub(crate) fn message(&self) -> String {
        match self {
            Self::MissingPrompt { variable_name } => {
                format!("Prompt \"{variable_name}\" does not exist.")
            }
            Self::InvalidPrompt {
                variable_name,
                messages,
            } => {
                let detail = messages.join(" ");
                format!("Prompt \"{variable_name}\" is invalid. {detail}")
            }
        }
    }

    /// Returns whether Manage Prompts is the only useful fix action.
    pub(crate) fn manage_prompts_only(&self) -> bool {
        matches!(self, Self::InvalidPrompt { .. })
    }
}

/// Validates every prompt definition in one report.
pub(crate) fn validate_report_prompts(report: &ReportDefinition) -> PromptValidationReport {
    let prompts = report
        .prompts
        .iter()
        .map(|prompt| (prompt.variable_name.clone(), validate_prompt(prompt)))
        .collect::<HashMap<_, _>>();
    PromptValidationReport { prompts }
}

/// Returns the first prompt issue that should block report execution.
pub(crate) fn validate_prompt_references(
    report: &ReportDefinition,
    validation: &PromptValidationReport,
) -> Option<PromptExecutionBlocker> {
    let defined_prompts = report
        .prompts
        .iter()
        .map(|prompt| prompt.variable_name.as_str())
        .collect::<HashSet<_>>();

    for variable_name in used_prompt_names(report) {
        if !defined_prompts.contains(variable_name.as_str()) {
            return Some(PromptExecutionBlocker::MissingPrompt { variable_name });
        }
        match validation.prompts.get(&variable_name) {
            Some(PromptValidationStatus::Valid) => {}
            Some(PromptValidationStatus::Invalid(issues)) => {
                return Some(PromptExecutionBlocker::InvalidPrompt {
                    variable_name,
                    messages: issues.iter().map(|issue| issue.message.clone()).collect(),
                });
            }
            None => return Some(PromptExecutionBlocker::MissingPrompt { variable_name }),
        }
    }

    None
}

/// Returns prompt variable names referenced by the structured query, preserving first-use order.
fn used_prompt_names(report: &ReportDefinition) -> Vec<String> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();
    for part in &report.query_parts {
        if let QueryPart::Prompt { variable_name } = part
            && seen.insert(variable_name.clone())
        {
            names.push(variable_name.clone());
        }
    }
    names
}

#[cfg(test)]
mod tests {
    use crate::prompt_validation::{PromptValidationStatus, validate_prompt_references};
    use crate::state::{
        PromptDataType, PromptPredefinedValuesConfig, QueryPart, ReportDefinition, ReportLayout,
        ReportPrompt,
    };

    use super::validate_report_prompts;

    /// Checks that missing prompt references block execution before SQL is run.
    #[test]
    fn report_validation_detects_query_references_to_missing_prompts() {
        /*
         * Query parts are the source of truth for prompt tokens.  A missing
         * prompt should become a fixable overlay error instead of turning into
         * NULL or malformed SQL at execution time.
         */
        let report = report_with_parts(vec![QueryPart::Prompt {
            variable_name: String::from("missing"),
        }]);
        let validation = validate_report_prompts(&report);
        assert!(validate_prompt_references(&report, &validation).is_some());
    }

    /// Checks that invalid referenced prompts also block execution.
    #[test]
    fn report_validation_detects_invalid_referenced_prompts() {
        /*
         * Invalid prompts that are not used do not need to block execution, but
         * invalid prompts referenced by the query must stop before prompting.
         */
        let mut report = report_with_parts(vec![QueryPart::Prompt {
            variable_name: String::from("choice"),
        }]);
        report.prompts.push(ReportPrompt {
            variable_name: String::from("choice"),
            prompt_message: String::from("Choice"),
            help_text: None,
            data_type: PromptDataType::PredefinedValues(PromptPredefinedValuesConfig {
                values: Vec::new(),
            }),
        });
        let validation = validate_report_prompts(&report);
        assert!(matches!(
            validation.prompts.get("choice"),
            Some(PromptValidationStatus::Invalid(_))
        ));
        assert!(validate_prompt_references(&report, &validation).is_some());
    }

    /// Builds a minimal report definition for report validation tests.
    fn report_with_parts(query_parts: Vec<QueryPart>) -> ReportDefinition {
        ReportDefinition {
            title: String::from("Test"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: QueryPart::render(&query_parts),
            query_parts,
            safe_mode: true,
            connection_name: None,
            selected_schema: None,
            layout: ReportLayout::Table,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        }
    }
}
