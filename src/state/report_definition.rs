use serde::{Deserialize, Serialize};

use super::{ReportLayout, ReportPrompt};

/// Stores one structured segment of a report query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum QueryPart {
    /// Plain SQL text that can be read without application-specific decoding.
    Text {
        /// Literal SQL fragment.
        value: String,
    },
    /// Reference to one report prompt variable.
    Prompt {
        /// Unique prompt variable name defined by the report.
        variable_name: String,
    },
    /// Reference to the currently selected schema for the report connection.
    SelectedSchema,
}

impl QueryPart {
    /// Wraps legacy SQL text in a single structured text segment.
    pub(crate) fn from_query_text(query_text: String) -> Vec<Self> {
        vec![Self::Text { value: query_text }]
    }

    /// Converts legacy rendered schema placeholders into structured schema parts.
    pub(crate) fn normalize_reserved_schema_tokens(parts: Vec<Self>) -> Vec<Self> {
        let mut normalized_parts = Vec::new();

        for part in parts {
            match part {
                Self::Text { value } => {
                    append_text_with_schema_tokens(&mut normalized_parts, &value);
                }
                Self::Prompt { variable_name } if variable_name.eq_ignore_ascii_case("schema") => {
                    // Older intermediate builds could save the reserved schema token as a normal
                    // prompt. Normalize on load so the runtime never asks the user for it.
                    normalized_parts.push(Self::SelectedSchema);
                }
                part => normalized_parts.push(part),
            }
        }

        normalized_parts
    }

    /// Renders structured query parts into the editor-visible SQL text.
    pub(crate) fn render(parts: &[Self]) -> String {
        parts
            .iter()
            .map(|part| match part {
                Self::Text { value } => value.clone(),
                Self::Prompt { variable_name } => format!("??{variable_name}??"),
                Self::SelectedSchema => String::from("??schema??"),
            })
            .collect()
    }
}

/// Appends text while splitting any rendered schema placeholder into a structured token.
fn append_text_with_schema_tokens(parts: &mut Vec<QueryPart>, value: &str) {
    let mut remaining = value;
    while let Some(token_index) = remaining.find("??schema??") {
        let (before_token, after_before) = remaining.split_at(token_index);
        if !before_token.is_empty() {
            parts.push(QueryPart::Text {
                value: before_token.to_string(),
            });
        }

        parts.push(QueryPart::SelectedSchema);
        remaining = &after_before["??schema??".len()..];
    }

    if !remaining.is_empty() {
        parts.push(QueryPart::Text {
            value: remaining.to_string(),
        });
    }
}

/// Stores the persisted report definition fields that can be saved to `.akh`.
#[derive(Clone, Debug)]
pub(crate) struct ReportDefinition {
    /// Human-readable report title shown in shell UI.
    pub(crate) title: String,
    /// Optional user-facing description of the report.
    pub(crate) description: Option<String>,
    /// Optional user-facing author or owner information for the report.
    pub(crate) author: Option<String>,
    /// SQL dialect used to validate and run the report query.
    pub(crate) sql_variant: String,
    /// SQL text stored as part of the report definition.
    pub(crate) query_text: String,
    /// Structured SQL parts used to disambiguate prompt variables from text.
    pub(crate) query_parts: Vec<QueryPart>,
    /// Whether the report editor should reject non-SELECT or mutating SQL.
    pub(crate) safe_mode: bool,
    /// Saved connection name embedded in the report file for later lookup.
    pub(crate) connection_name: Option<String>,
    /// Saved schema name selected for reports that use the reserved schema token.
    pub(crate) selected_schema: Option<String>,
    /// Saved renderer choice used to reopen the report in the same presentation mode.
    pub(crate) layout: ReportLayout,
    /// Legacy saved zoom value imported from older report files.
    #[allow(dead_code)]
    pub(crate) zoom_percent: f64,
    /// Prompt variables defined for the report query.
    pub(crate) prompts: Vec<ReportPrompt>,
}

impl ReportDefinition {
    /// Default zoom used when a report does not specify a valid saved value.
    pub(crate) const DEFAULT_ZOOM_PERCENT: f64 = 100.0;
}

#[cfg(test)]
mod tests {
    use super::QueryPart;

    #[test]
    fn normalize_reserved_schema_tokens_splits_rendered_tokens_from_text_parts() {
        /*
         * Older files can contain the editor-visible ??schema?? token inside a plain text query
         * part. The runtime needs a structured SelectedSchema part so the footer schema selector
         * is shown and the query builder substitutes the selected schema value.
         */
        let normalized = QueryPart::normalize_reserved_schema_tokens(vec![QueryPart::Text {
            value: String::from("select * from ??schema??.device_log"),
        }]);

        assert_eq!(
            normalized,
            vec![
                QueryPart::Text {
                    value: String::from("select * from "),
                },
                QueryPart::SelectedSchema,
                QueryPart::Text {
                    value: String::from(".device_log"),
                },
            ],
            "The rendered schema token should be upgraded into a structured query part."
        );
    }

    #[test]
    fn normalize_reserved_schema_tokens_converts_prompt_named_schema() {
        /*
         * Some development builds treated ??schema?? as a normal prompt. That would incorrectly
         * show a prompt dialog instead of using the selected schema dropdown.
         */
        let normalized = QueryPart::normalize_reserved_schema_tokens(vec![QueryPart::Prompt {
            variable_name: String::from("schema"),
        }]);

        assert_eq!(
            normalized,
            vec![QueryPart::SelectedSchema],
            "The reserved schema prompt name should be loaded as the selected-schema token."
        );
    }
}
