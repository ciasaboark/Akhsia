use std::collections::{HashMap, HashSet};

use crate::state::{QueryPart, ReportAttachmentsV1, ReportDefinition};

use super::{PromptValidationReport, PromptValidationStatus, validate_prompt};

/// Describes a prompt-related problem that blocks query execution.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum PromptExecutionBlocker {
    /// The query references a prompt variable that is not defined on the report.
    MissingPrompt {
        /// User-facing query name containing the invalid prompt reference.
        query_name: String,
        /// Missing report-level prompt variable name.
        variable_name: String,
    },
    /// The query references a prompt whose configuration is invalid.
    InvalidPrompt {
        /// User-facing query name containing the invalid prompt reference.
        query_name: String,
        /// Invalid report-level prompt variable name.
        variable_name: String,
        /// Validation messages produced for the prompt definition.
        messages: Vec<String>,
    },
}

impl PromptExecutionBlocker {
    /// Returns the user-facing overlay message for this blocker.
    pub(crate) fn message(&self) -> String {
        match self {
            Self::MissingPrompt {
                query_name,
                variable_name,
            } => {
                format!(
                    "Query \"{query_name}\" references prompt \"{variable_name}\", but that prompt does not exist."
                )
            }
            Self::InvalidPrompt {
                query_name,
                variable_name,
                messages,
            } => {
                let detail = messages.join(" ");
                format!(
                    "Query \"{query_name}\" references prompt \"{variable_name}\", but that prompt is invalid. {detail}"
                )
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

    for (query_name, variable_name) in used_prompt_names(report) {
        if !defined_prompts.contains(variable_name.as_str()) {
            return Some(PromptExecutionBlocker::MissingPrompt {
                query_name,
                variable_name,
            });
        }
        match validation.prompts.get(&variable_name) {
            Some(PromptValidationStatus::Valid) => {}
            Some(PromptValidationStatus::Invalid(issues)) => {
                return Some(PromptExecutionBlocker::InvalidPrompt {
                    query_name,
                    variable_name,
                    messages: issues.iter().map(|issue| issue.message.clone()).collect(),
                });
            }
            None => {
                return Some(PromptExecutionBlocker::MissingPrompt {
                    query_name,
                    variable_name,
                });
            }
        }
    }

    None
}

/// Returns prompt variable names with their query names, preserving first-use order.
fn used_prompt_names(report: &ReportDefinition) -> Vec<(String, String)> {
    let mut seen = HashSet::new();
    let mut names = Vec::new();

    if report.queries.is_empty() {
        collect_prompt_names_for_query(
            ReportDefinition::DEFAULT_QUERY_NAME,
            &report.query_parts,
            &mut seen,
            &mut names,
        );
    } else {
        for query in &report.queries {
            collect_prompt_names_for_query(&query.name, &query.query_parts, &mut seen, &mut names);
        }
    }

    names
}

/// Appends prompt names found in one query while keeping first-use order.
fn collect_prompt_names_for_query(
    query_name: &str,
    query_parts: &[QueryPart],
    seen: &mut HashSet<String>,
    names: &mut Vec<(String, String)>,
) {
    for part in query_parts {
        if let QueryPart::Prompt { variable_name } = part
            && seen.insert(variable_name.clone())
        {
            names.push((query_name.to_string(), variable_name.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use crate::prompt_validation::{PromptValidationStatus, validate_prompt_references};
    use crate::state::{
        PromptDataType, PromptPredefinedValuesConfig, QueryPart, ReportAssetsV1,
        ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportPrompt, ReportQuery,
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
        let blocker = validate_prompt_references(&report, &validation)
            .expect("The missing prompt should block execution before SQL is sent to a database.");
        assert!(
            blocker
                .message()
                .contains(ReportDefinition::DEFAULT_QUERY_NAME),
            "Legacy single-query reports should identify the default numbered query in the error message."
        );
        assert!(
            blocker.message().contains("missing"),
            "The user-facing message should include the missing prompt name."
        );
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
        let blocker = validate_prompt_references(&report, &validation)
            .expect("Invalid referenced prompts should block execution.");
        assert!(
            blocker
                .message()
                .contains(ReportDefinition::DEFAULT_QUERY_NAME),
            "Invalid prompt errors should name the query that referenced the broken prompt."
        );
    }

    /// Checks that prompt errors identify the named query that used the prompt.
    #[test]
    fn report_validation_names_the_query_with_the_missing_prompt() {
        /*
         * Multi-query reports need more precise error messages than the old
         * single-query flow. Without the query name, the user would have to
         * inspect every query tab to find the missing prompt token.
         */
        let mut report = report_with_parts(Vec::new());
        report.queries = vec![
            ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("Summary"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("select 1"),
                query_parts: QueryPart::from_query_text(String::from("select 1")),
                connection_name: None,
            },
            ReportQuery {
                query_uuid: crate::state::ReportQuery::new_uuid(),
                name: String::from("Details"),
                sql_variant: String::from("Generic SQL"),
                query_text: String::from("select ??missing_detail??"),
                query_parts: vec![QueryPart::Prompt {
                    variable_name: String::from("missing_detail"),
                }],
                connection_name: None,
            },
        ];

        let validation = validate_report_prompts(&report);
        let blocker = validate_prompt_references(&report, &validation)
            .expect("The second query should block execution with a missing prompt reference.");

        assert!(
            blocker.message().contains("Details"),
            "The blocker should name the query that actually referenced the missing prompt."
        );
        assert!(
            blocker.message().contains("missing_detail"),
            "The blocker should still include the missing prompt variable name."
        );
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
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: Vec::new(),
        }
    }
}
