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
    /// Numeric prompt with optional numeric bounds.
    Number(PromptNumberConfig),
    /// Date prompt with a typed or smart default date value.
    Date(PromptDateConfig),
    /// Time prompt with a typed default and custom time format.
    Time(PromptTimeConfig),
    /// Date-time prompt with a smart or typed date plus a typed time.
    DateTime(PromptDateTimeConfig),
    /// Picklist prompt backed by a static list of predefined values.
    PredefinedValues(PromptPredefinedValuesConfig),
}

impl PromptDataType {
    /// Returns the user-visible prompt data type label.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::String(_) => "String",
            Self::Number(_) => "Number",
            Self::Date(_) => "Date",
            Self::Time(_) => "Time",
            Self::DateTime(_) => "Date-Time",
            Self::PredefinedValues(_) => "Predefined Values",
        }
    }
}

/// Stores how the first shown value for a date prompt should be produced.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PromptDateDefaultKind {
    /// User typed a literal date value or left the default blank.
    #[default]
    TypeIn,
    /// Resolve the default to the current local date.
    Today,
    /// Resolve the default to the next local date.
    Tomorrow,
    /// Resolve the default to the previous local date.
    Yesterday,
    /// Resolve the default to the most recent Sunday.
    BeginningOfWeek,
    /// Resolve the default to the next Saturday, or today if today is Saturday.
    EndOfWeek,
}

impl PromptDateDefaultKind {
    /// Returns the user-facing label for the date default kind.
    pub(crate) fn label(&self) -> &'static str {
        match self {
            Self::TypeIn => "Type In",
            Self::Today => "Today",
            Self::Tomorrow => "Tomorrow",
            Self::Yesterday => "Yesterday",
            Self::BeginningOfWeek => "Beginning of Week",
            Self::EndOfWeek => "End of Week",
        }
    }

    /// Returns the stable combo-box identifier for the date default kind.
    pub(crate) fn id(&self) -> &'static str {
        match self {
            Self::TypeIn => "type_in",
            Self::Today => "today",
            Self::Tomorrow => "tomorrow",
            Self::Yesterday => "yesterday",
            Self::BeginningOfWeek => "beginning_of_week",
            Self::EndOfWeek => "end_of_week",
        }
    }

    /// Converts a stable combo-box identifier back into a date default kind.
    pub(crate) fn from_id(id: &str) -> Self {
        match id {
            "today" => Self::Today,
            "tomorrow" => Self::Tomorrow,
            "yesterday" => Self::Yesterday,
            "beginning_of_week" => Self::BeginningOfWeek,
            "end_of_week" => Self::EndOfWeek,
            _ => Self::TypeIn,
        }
    }

    /// Returns whether this kind uses a literal user-entered date field.
    pub(crate) fn uses_typed_value(&self) -> bool {
        matches!(self, Self::TypeIn)
    }
}

/// Stores date prompt defaults and the format used for typed/displayed dates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptDateConfig {
    /// Whether the default date is typed directly or computed when prompted.
    #[serde(default)]
    pub(crate) default_kind: PromptDateDefaultKind,
    /// Optional typed default value used when `default_kind` is `TypeIn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_value: Option<String>,
    /// Custom date format using Y/M/D token blocks, such as `YYYY-MM-DD`.
    #[serde(default = "default_date_format")]
    pub(crate) date_format: String,
}

impl Default for PromptDateConfig {
    /// Creates a typed date prompt using the standard ISO-like date format.
    fn default() -> Self {
        Self {
            default_kind: PromptDateDefaultKind::TypeIn,
            default_value: None,
            date_format: default_date_format(),
        }
    }
}

/// Returns the default user-editable date format for date prompt values.
fn default_date_format() -> String {
    String::from("YYYY-MM-DD")
}

/// Stores time prompt defaults and the format used for typed/displayed times.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptTimeConfig {
    /// Optional typed default value inserted when the prompt is first shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_value: Option<String>,
    /// Custom time format using h/H/m/s token blocks, such as `HH:mm:ss`.
    #[serde(default = "default_time_format")]
    pub(crate) time_format: String,
}

impl Default for PromptTimeConfig {
    /// Creates a time prompt using a 24-hour default format.
    fn default() -> Self {
        Self {
            default_value: None,
            time_format: default_time_format(),
        }
    }
}

/// Returns the default user-editable time format for time prompt values.
fn default_time_format() -> String {
    String::from("HH:mm:ss")
}

/// Stores date-time prompt defaults and the combined date-time format string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptDateTimeConfig {
    /// Whether the default date is typed directly or computed when prompted.
    #[serde(default)]
    pub(crate) date_default_kind: PromptDateDefaultKind,
    /// Optional typed default date used when `date_default_kind` is `TypeIn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_date: Option<String>,
    /// Optional typed default time. Blank means the user must supply a value later.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_time: Option<String>,
    /// Custom date-time format using date and time prompt token blocks.
    #[serde(default = "default_date_time_format")]
    pub(crate) date_time_format: String,
}

impl Default for PromptDateTimeConfig {
    /// Creates a date-time prompt using an ISO-like date and 24-hour time format.
    fn default() -> Self {
        Self {
            date_default_kind: PromptDateDefaultKind::TypeIn,
            default_date: None,
            default_time: None,
            date_time_format: default_date_time_format(),
        }
    }
}

/// Returns the default user-editable date-time format for prompt values.
fn default_date_time_format() -> String {
    String::from("YYYY-MM-DD HH:mm:ss")
}

/// Stores the static picklist values for a predefined-values prompt.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptPredefinedValuesConfig {
    /// Values shown to the user, with the first value acting as the default.
    pub(crate) values: Vec<String>,
}

/// Stores number prompt defaults and optional numeric validation bounds.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PromptNumberConfig {
    /// Optional default value inserted when the prompt is first shown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) default_value: Option<String>,
    /// Optional minimum allowed numeric value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) min_value: Option<String>,
    /// Optional maximum allowed numeric value.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(crate) max_value: Option<String>,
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
