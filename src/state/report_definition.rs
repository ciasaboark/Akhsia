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
}

impl QueryPart {
    /// Wraps legacy SQL text in a single structured text segment.
    pub(crate) fn from_query_text(query_text: String) -> Vec<Self> {
        vec![Self::Text { value: query_text }]
    }

    /// Renders structured query parts into the editor-visible SQL text.
    pub(crate) fn render(parts: &[Self]) -> String {
        parts
            .iter()
            .map(|part| match part {
                Self::Text { value } => value.clone(),
                Self::Prompt { variable_name } => format!("??{variable_name}??"),
            })
            .collect()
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
