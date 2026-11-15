use std::collections::HashMap;

use crate::state::{PromptDataType, QueryPart, ReportAttachmentsV1, ReportDefinition, ReportQuery};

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
    if let Some(query) = report.queries.first() {
        return build_executable_query_for_query(report, query, prompt_values);
    }

    build_executable_query_from_parts(
        report,
        &report.query_text,
        &report.query_parts,
        prompt_values,
        &report.sql_variant,
    )
}

/// Renders a selected named report query into executable SQL plus parameters.
pub(crate) fn build_executable_query_for_query(
    report: &ReportDefinition,
    query: &ReportQuery,
    prompt_values: &HashMap<String, String>,
) -> ExecutableQuery {
    build_executable_query_from_parts(report, &query.query_text, &query.query_parts, prompt_values, &query.sql_variant)
}

/// Renders query text/parts into executable SQL using report-level prompt metadata.
fn build_executable_query_from_parts(
    report: &ReportDefinition,
    query_text: &str,
    query_parts: &[QueryPart],
    prompt_values: &HashMap<String, String>,
    sql_variant: &str,
) -> ExecutableQuery {
    if query_parts.is_empty() {
        return ExecutableQuery {
            sql: query_text.to_string(),
            params: Vec::new(),
        };
    }

    let mut sql = String::new();
    let mut params = Vec::new();

    for part in query_parts {
        match part {
            QueryPart::Text { value } => sql.push_str(value),
            QueryPart::Prompt { variable_name } => {
                sql.push('?');
                params.push(parameter_for_prompt(report, prompt_values, variable_name));
            }
            QueryPart::SelectedSchema => {
                if let Some(schema_name) = report.selected_schema.as_deref() {
                    sql.push_str(&schema_identifier(schema_name, sql_variant));
                }
            }
        }
    }

    ExecutableQuery { sql, params }
}

/// Renders one logical schema identifier. Preserve legacy bare ASCII names;
/// punctuation, whitespace, and quotes must remain identifier data, never SQL.
fn schema_identifier(name: &str, variant: &str) -> String {
    let mut chars = name.chars();
    let bare = chars.next().is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_');
    if bare { return name.to_string(); }
    if variant == "MySQL" {
        format!("`{}`", name.replace('`', "``"))
    } else {
        format!("\"{}\"", name.replace('"', "\"\""))
    }
}

#[cfg(test)]
mod schema_safety_tests {
    /// Hostile schema text is a single quoted identifier, including delimiters
    /// that otherwise could append a write after an innocuous SELECT.
    #[test]
    fn schema_fragments_cannot_become_statements() {
        assert_eq!(super::schema_identifier("main; DELETE FROM items; --", "SQLite"),
            "\"main; DELETE FROM items; --\"");
        assert_eq!(super::schema_identifier("a\"b", "PostgreSQL"), "\"a\"\"b\"");
        assert_eq!(super::schema_identifier("a`b", "MySQL"), "`a``b`");
        assert_eq!(super::schema_identifier("PUBLIC", "Snowflake"), "PUBLIC");
    }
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
        PromptDataType, PromptNumberConfig, PromptStringConfig, QueryPart, ReportAssetsV1,
        ReportAttachmentsV1, ReportDefinition, ReportLayout, ReportPrompt, ReportQuery,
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
            queries: Vec::new(),
            selected_schema: None,
            layout: ReportLayout::Table,
            page_layout: None,
            assets: ReportAssetsV1::default(),
            attachments: ReportAttachmentsV1::default(),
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

    /// Rebuilds the entire audit corpus through the real renderer. Hostile
    /// prompt values must stay in the ordered parameter vector; schema values
    /// must become identifiers instead of appending executable statements.
    #[test]
    fn audit_corpus_preserves_parameter_and_schema_boundaries() {
        let fixture: serde_json::Value = serde_json::from_str(include_str!(
            "../../tests/fixtures/sql_safety_audit.json")).unwrap();
        for case in fixture["cases"].as_array().unwrap() {
            let parts = case["parts"].as_array().map(|parts| parts.iter().map(|part| {
                match part["kind"].as_str().unwrap() {
                    "prompt" => QueryPart::Prompt { variable_name: String::from("p") },
                    "schema" => QueryPart::SelectedSchema,
                    _ => QueryPart::Text { value: part["value"].as_str().unwrap().to_string() },
                }
            }).collect()).unwrap_or_default();
            let mut report = report_with_parts(parts);
            report.query_text = case["sql"].as_str().unwrap().to_string();
            report.selected_schema = case["selected_schema"].as_str().map(String::from);
            report.prompts[0].variable_name = String::from("p");
            if case["prompt_number"].as_bool() == Some(true) {
                report.prompts[0].data_type = report.prompts[1].data_type.clone();
            }
            let values = case["prompt_value"].as_str().map(|value|
                HashMap::from([(String::from("p"), value.to_string())])).unwrap_or_default();
            for variant in ["SQLite", "Generic SQL", "PostgreSQL", "MySQL", "Snowflake"] {
                report.sql_variant = variant.to_string();
                let prepared = build_executable_query(&report, &values);
                if let Some(schema) = report.selected_schema.as_deref() {
                    assert!(prepared.params.is_empty());
                    if !schema.contains('\0') {
                        assert!(crate::ui::sql_execution_review_reasons(variant, &prepared.sql).is_empty(),
                            "{}: schema data must remain a harmless identifier: {:?}", case["id"], prepared.sql);
                    }
                } else {
                    assert_eq!(prepared.sql, case["audit_prepared_sql"].as_str().unwrap(),
                        "{}: binding must never interpolate prompt contents", case["id"]);
                }
                let expected_count = report.query_parts.iter().filter(|part|
                    matches!(part, QueryPart::Prompt { .. })).count();
                assert_eq!(prepared.params.len(), expected_count);
                for parameter in prepared.params {
                    let expected = values.get("p").unwrap();
                    match parameter {
                        QueryParameter::Text(value) => {
                            assert_ne!(case["prompt_number"].as_bool(), Some(true));
                            assert_eq!(&value, expected);
                        }
                        QueryParameter::Number(value) => {
                            assert_eq!(case["prompt_number"].as_bool(), Some(true));
                            assert_eq!(&value, expected);
                        }
                    }
                }
            }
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

    #[test]
    fn selected_report_query_is_rendered_with_report_level_prompt_metadata() {
        /*
         * Multi-query execution will call the renderer once for each selected
         * query. Prompt definitions and prompt values stay report-level, so the
         * per-query renderer must use the selected query text/parts while still
         * consulting the parent report to decide which values are numeric.
         */
        let report = report_with_parts(Vec::new());
        let query = ReportQuery {
            query_uuid: ReportQuery::new_uuid(),
            name: String::from("Details"),
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select * from people where age >= ??age??"),
            query_parts: vec![
                QueryPart::Text {
                    value: String::from("select * from people where age >= "),
                },
                QueryPart::Prompt {
                    variable_name: String::from("age"),
                },
            ],
            connection_name: Some(String::from("Reporting")),
        };
        let values = HashMap::from([(String::from("age"), String::from("37"))]);

        assert_eq!(
            super::build_executable_query_for_query(&report, &query, &values),
            ExecutableQuery {
                sql: String::from("select * from people where age >= ?"),
                params: vec![QueryParameter::Number(String::from("37"))],
            },
            "Selected query rendering should use the query's SQL while keeping report-level prompt type handling."
        );
    }
}
