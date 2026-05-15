use serde::{Deserialize, Serialize};

/// Defines one prompt variable that can be inserted into a report query.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct ReportPrompt {
    /// Unique variable name used by placeholders in the report SQL.
    pub(crate) variable_name: String,
    /// User-facing message shown when collecting the prompt value.
    pub(crate) prompt_message: String,
    /// Optional helper text shown alongside the prompt input.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) help_text: Option<String>,
    /// Data type and validation configuration for the prompt value.
    pub(crate) data_type: PromptDataType,
}

/// Stores the data-type-specific prompt configuration.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(crate) enum PromptDataType {
    /// Text prompt with optional length bounds.
    String(PromptStringConfig),
}

impl PromptDataType {
    /// Returns the user-visible prompt data type label.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::String(_) => "String",
        }
    }
}

/// Stores string prompt defaults and optional length validation rules.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptStringConfig {
    /// Optional default value inserted when the prompt is first shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_value: Option<String>,
    /// Optional minimum allowed string length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) min_length: Option<u32>,
    /// Optional maximum allowed string length.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_length: Option<u32>,
}
