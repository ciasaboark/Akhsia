use std::collections::HashMap;

use crate::state::{PromptDataType, QueryPart, ReportDefinition};

/// Stores one runtime query parameter value after prompt tokens are resolved.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum QueryParameter {
    /// Text-like prompt value, including strings, dates, times, date-times, and picklists.
    Text(String),
    /// Numeric prompt value. The backend can parse this into the best local numeric type.
    Number(String),
}

/// Stores SQL text and the ordered parameter values that should be bound to it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ExecutableQuery {
    /// SQL text sent to the database driver, using `?` positional parameter markers.
    pub(crate) sql: String,
    /// Prompt values ordered by their corresponding `?` marker positions.
    pub(crate) params: Vec<QueryParameter>,
}

/// Renders one report query into executable SQL plus ordered prompt parameters.
pub(crate) fn build_executable_query(
    report: &ReportDefinition,
    prompt_values: &HashMap<String, String>,
) -> ExecutableQuery {
    if report.query_parts.is_empty() {
        return ExecutableQuery {
            sql: report.query_text.clone(),
            params: Vec::new(),
        };
    }

    let mut sql = String::new();
    let mut params = Vec::new();

    for part in &report.query_parts {
        match part {
            QueryPart::Text { value } => sql.push_str(value),
            QueryPart::Prompt { variable_name } => {
                sql.push('?');
                params.push(parameter_for_prompt(report, prompt_values, variable_name));
            }
            QueryPart::SelectedSchema => {
                if let Some(schema_name) = report.selected_schema.as_deref() {
                    sql.push_str(schema_name);
                }
            }
        }
    }

    ExecutableQuery { sql, params }
}

/// Converts one prompt reference into the value that should be bound for it.
fn parameter_for_prompt(
    report: &ReportDefinition,
    prompt_values: &HashMap<String, String>,
    variable_name: &str,
) -> QueryParameter {
    let value = prompt_values
        .get(variable_name)
        .cloned()
        .unwrap_or_default();
    let is_number = report
        .prompts
        .iter()
        .find(|prompt| prompt.variable_name == variable_name)
        .map(|prompt| matches!(prompt.data_type, PromptDataType::Number(_)))
        .unwrap_or(false);

    /*
     * Unknown prompts are blocked before execution by prompt reference
     * validation. If malformed state still reaches this point, binding the
     * value as text is safer than injecting anything into the SQL string.
     */
    if is_number {
        QueryParameter::Number(value)
    } else {
        QueryParameter::Text(value)
    }
}

#[cfg(test)]
mod tests {
    use super::{ExecutableQuery, QueryParameter, build_executable_query};
    use crate::state::{
        PromptDataType, PromptNumberConfig, PromptStringConfig, QueryPart, ReportDefinition,
        ReportLayout, ReportPrompt,
    };
    use std::collections::HashMap;

    /// Builds a report definition with structured prompt parts for renderer tests.
    fn report_with_parts(query_parts: Vec<QueryPart>) -> ReportDefinition {
        ReportDefinition {
            title: String::from("Prompted Report"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: QueryPart::render(&query_parts),
            query_parts,
            safe_mode: true,
            connection_name: Some(String::from("Reporting")),
            selected_schema: None,
            layout: ReportLayout::Table,
            zoom_percent: ReportDefinition::DEFAULT_ZOOM_PERCENT,
            prompts: vec![
                ReportPrompt {
                    variable_name: String::from("name"),
                    prompt_message: String::from("Name"),
                    help_text: None,
                    data_type: PromptDataType::String(PromptStringConfig::default()),
                },
                ReportPrompt {
                    variable_name: String::from("age"),
                    prompt_message: String::from("Age"),
                    help_text: None,
                    data_type: PromptDataType::Number(PromptNumberConfig::default()),
                },
            ],
        }
    }

    #[test]
    fn executable_query_replaces_prompt_parts_with_positional_markers() {
        /*
         * Prompt values must not be interpolated into executable SQL. This test
         * checks the important safety boundary: query text uses `?` markers,
         * while values remain in a separate ordered parameter list.
         */
        let report = report_with_parts(vec![
            QueryPart::Text {
                value: String::from("select * from people where name = "),
            },
            QueryPart::Prompt {
                variable_name: String::from("name"),
            },
            QueryPart::Text {
                value: String::from(" and age >= "),
            },
            QueryPart::Prompt {
                variable_name: String::from("age"),
            },
        ]);
        let values = HashMap::from([
            (String::from("name"), String::from("O'Brien")),
            (String::from("age"), String::from("21")),
        ]);

        assert_eq!(
            build_executable_query(&report, &values),
            ExecutableQuery {
                sql: String::from("select * from people where name = ? and age >= ?"),
                params: vec![
                    QueryParameter::Text(String::from("O'Brien")),
                    QueryParameter::Number(String::from("21")),
                ],
            },
            "Executable SQL should carry prompt values out-of-band so quotes in prompt values never alter the query text."
        );
    }

    #[test]
    fn repeated_prompt_references_are_bound_repeatedly_in_order() {
        /*
         * ODBC and SQLite parameters are positional. Reusing the same report
         * prompt twice in SQL still requires two bound parameter entries.
         */
        let report = report_with_parts(vec![
            QueryPart::Text {
                value: String::from("select * from orders where id = "),
            },
            QueryPart::Prompt {
                variable_name: String::from("age"),
            },
            QueryPart::Text {
                value: String::from(" or parent_id = "),
            },
            QueryPart::Prompt {
                variable_name: String::from("age"),
            },
        ]);
        let values = HashMap::from([(String::from("age"), String::from("42"))]);

        assert_eq!(
            build_executable_query(&report, &values).params,
            vec![
                QueryParameter::Number(String::from("42")),
                QueryParameter::Number(String::from("42")),
            ],
            "Every prompt occurrence should produce a matching positional parameter value."
        );
    }

    #[test]
    fn legacy_query_without_parts_executes_without_parameters() {
        /*
         * Older imported report state may not have structured parts populated.
         * The execution renderer should preserve that SQL exactly and avoid
         * inventing parameters.
         */
        let mut report = report_with_parts(Vec::new());
        report.query_text = String::from("select 1");

        assert_eq!(
            build_executable_query(&report, &HashMap::new()),
            ExecutableQuery {
                sql: String::from("select 1"),
                params: Vec::new(),
            },
            "Reports without structured prompt parts should keep executing their stored query text unchanged."
        );
    }

    #[test]
    fn selected_schema_parts_are_substituted_as_sql_identifiers() {
        /*
         * Schema names are identifiers, not values, so database drivers cannot
         * bind them through `?` parameters. The renderer substitutes the
         * selected schema string while keeping normal prompts parameterized.
         */
        let mut report = report_with_parts(vec![
            QueryPart::Text {
                value: String::from("select * from "),
            },
            QueryPart::SelectedSchema,
            QueryPart::Text {
                value: String::from(".device_log where name = "),
            },
            QueryPart::Prompt {
                variable_name: String::from("name"),
            },
        ]);
        report.selected_schema = Some(String::from("PUBLIC"));
        let values = HashMap::from([(String::from("name"), String::from("Printer"))]);

        assert_eq!(
            build_executable_query(&report, &values),
            ExecutableQuery {
                sql: String::from("select * from PUBLIC.device_log where name = ?"),
                params: vec![QueryParameter::Text(String::from("Printer"))],
            },
            "Only schema identifiers should be substituted into SQL; prompt values should remain parameters."
        );
    }
}
