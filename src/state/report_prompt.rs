use serde::{Deserialize, Serialize};

use crate::prompt_format::{PromptFormatKind, from_old_format};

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

/// Which tokens a saved format is written with. Reports from version 1.1.0 and before do not say, and use the old ones.
#[derive(Clone, Copy, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum SavedTokens {
    #[default]
    Old,
    Moment,
}

impl SavedTokens {
    /// The format with the tokens that are used now.
    fn current(self, kind: PromptFormatKind, format: String) -> String {
        match self {
            Self::Old => from_old_format(kind, &format),
            Self::Moment => format,
        }
    }
}

/// Stores how the first shown value for a date prompt should be produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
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
    /// Every kind, in the order that they are offered.
    pub(crate) const ALL: [Self; 6] =
        [Self::TypeIn, Self::Today, Self::Tomorrow, Self::Yesterday, Self::BeginningOfWeek, Self::EndOfWeek];

    /// Returns the user-facing label for the date default kind.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TypeIn => "Type In",
            Self::Today => "Today",
            Self::Tomorrow => "Tomorrow",
            Self::Yesterday => "Yesterday",
            Self::BeginningOfWeek => "Beginning of Week",
            Self::EndOfWeek => "End of Week",
        }
    }

    /// Returns whether this kind uses a literal user-entered date field.
    pub(crate) fn uses_typed_value(self) -> bool {
        matches!(self, Self::TypeIn)
    }
}

/// Stores how the first shown time of a time or date-time prompt should be produced.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum PromptTimeDefaultKind {
    /// User typed a literal time value or left the default blank.
    #[default]
    TypeIn,
    /// Midnight.
    StartOfDay,
    /// 12:00.
    Noon,
    /// The last moment before midnight.
    EndOfDay,
    /// The time at which the prompt is shown.
    CurrentTime,
    /// The current time without its minutes and seconds.
    StartOfHour,
}

impl PromptTimeDefaultKind {
    /// Every kind, in the order that they are offered.
    pub(crate) const ALL: [Self; 6] =
        [Self::TypeIn, Self::StartOfDay, Self::Noon, Self::EndOfDay, Self::CurrentTime, Self::StartOfHour];

    /// Returns the user-facing label for the time default kind.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::TypeIn => "Type In",
            Self::StartOfDay => "Start of Day",
            Self::Noon => "Noon",
            Self::EndOfDay => "End of Day",
            Self::CurrentTime => "Current Time",
            Self::StartOfHour => "Start of Current Hour",
        }
    }

    /// Returns whether this kind uses a literal user-entered time field.
    pub(crate) fn uses_typed_value(self) -> bool {
        self == Self::TypeIn
    }
}

/// Stores date prompt defaults and the format used for typed/displayed dates.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedDateConfig", into = "SavedDateConfig")]
pub(crate) struct PromptDateConfig {
    /// Whether the default date is typed directly or computed when prompted.
    pub(crate) default_kind: PromptDateDefaultKind,
    /// Optional typed default value used when `default_kind` is `TypeIn`.
    pub(crate) default_value: Option<String>,
    /// Date format in Moment.js tokens, such as `YYYY-MM-DD`.
    pub(crate) date_format: String,
    /// The code of the language of names, such as `de`. `None` is the language of the computer that the report is used on.
    pub(crate) language: Option<String>,
}

/// How a [`PromptDateConfig`] is saved.
#[derive(Clone, Serialize, Deserialize)]
struct SavedDateConfig {
    #[serde(default)]
    default_kind: PromptDateDefaultKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_value: Option<String>,
    #[serde(default = "default_date_format")]
    date_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default)]
    tokens: SavedTokens,
}

impl From<SavedDateConfig> for PromptDateConfig {
    fn from(saved: SavedDateConfig) -> Self {
        let SavedDateConfig { default_kind, default_value, date_format, language, tokens } = saved;
        let date_format = tokens.current(PromptFormatKind::Date, date_format);
        Self { default_kind, default_value, date_format, language }
    }
}

impl From<PromptDateConfig> for SavedDateConfig {
    fn from(config: PromptDateConfig) -> Self {
        let PromptDateConfig { default_kind, default_value, date_format, language } = config;
        Self { default_kind, default_value, date_format, language, tokens: SavedTokens::Moment }
    }
}

impl Default for PromptDateConfig {
    /// Creates a typed date prompt using the standard ISO-like date format.
    fn default() -> Self {
        Self {
            default_kind: PromptDateDefaultKind::TypeIn,
            default_value: None,
            date_format: default_date_format(),
            language: None,
        }
    }
}

/// Returns the default user-editable date format for date prompt values.
fn default_date_format() -> String {
    String::from("YYYY-MM-DD")
}

/// Stores time prompt defaults and the format used for typed/displayed times.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedTimeConfig", into = "SavedTimeConfig")]
pub(crate) struct PromptTimeConfig {
    /// Whether the default time is typed directly or a standard one.
    pub(crate) default_kind: PromptTimeDefaultKind,
    /// Optional typed default value used when `default_kind` is `TypeIn`.
    pub(crate) default_value: Option<String>,
    /// Time format in Moment.js tokens, such as `HH:mm:ss`.
    pub(crate) time_format: String,
    /// The code of the language of names, such as `de`. `None` is the language of the computer that the report is used on.
    pub(crate) language: Option<String>,
}

/// How a [`PromptTimeConfig`] is saved.
#[derive(Clone, Serialize, Deserialize)]
struct SavedTimeConfig {
    #[serde(default)]
    default_kind: PromptTimeDefaultKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_value: Option<String>,
    #[serde(default = "default_time_format")]
    time_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default)]
    tokens: SavedTokens,
}

impl From<SavedTimeConfig> for PromptTimeConfig {
    fn from(saved: SavedTimeConfig) -> Self {
        let SavedTimeConfig { default_kind, default_value, time_format, language, tokens } = saved;
        let time_format = tokens.current(PromptFormatKind::Time, time_format);
        Self { default_kind, default_value, time_format, language }
    }
}

impl From<PromptTimeConfig> for SavedTimeConfig {
    fn from(config: PromptTimeConfig) -> Self {
        let PromptTimeConfig { default_kind, default_value, time_format, language } = config;
        Self { default_kind, default_value, time_format, language, tokens: SavedTokens::Moment }
    }
}

impl Default for PromptTimeConfig {
    /// Creates a time prompt using a 24-hour default format.
    fn default() -> Self {
        Self {
            default_kind: PromptTimeDefaultKind::TypeIn,
            default_value: None,
            time_format: default_time_format(),
            language: None,
        }
    }
}

/// Returns the default user-editable time format for time prompt values.
fn default_time_format() -> String {
    String::from("HH:mm:ss")
}

/// Stores date-time prompt defaults and the combined date-time format string.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(from = "SavedDateTimeConfig", into = "SavedDateTimeConfig")]
pub(crate) struct PromptDateTimeConfig {
    /// Whether the default date is typed directly or computed when prompted.
    pub(crate) date_default_kind: PromptDateDefaultKind,
    /// Optional typed default date used when `date_default_kind` is `TypeIn`.
    pub(crate) default_date: Option<String>,
    /// Whether the default time is typed directly or a standard one.
    pub(crate) time_default_kind: PromptTimeDefaultKind,
    /// Optional typed default time used when `time_default_kind` is `TypeIn`. Blank means the user must supply a value later.
    pub(crate) default_time: Option<String>,
    /// Date and time format in Moment.js tokens.
    pub(crate) date_time_format: String,
    /// The code of the language of names, such as `de`. `None` is the language of the computer that the report is used on.
    pub(crate) language: Option<String>,
}

/// How a [`PromptDateTimeConfig`] is saved.
#[derive(Clone, Serialize, Deserialize)]
struct SavedDateTimeConfig {
    #[serde(default)]
    date_default_kind: PromptDateDefaultKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_date: Option<String>,
    #[serde(default)]
    time_default_kind: PromptTimeDefaultKind,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    default_time: Option<String>,
    #[serde(default = "default_date_time_format")]
    date_time_format: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    language: Option<String>,
    #[serde(default)]
    tokens: SavedTokens,
}

impl From<SavedDateTimeConfig> for PromptDateTimeConfig {
    fn from(saved: SavedDateTimeConfig) -> Self {
        let SavedDateTimeConfig { date_default_kind, default_date, time_default_kind, default_time, date_time_format, language, tokens } = saved;
        let date_time_format = tokens.current(PromptFormatKind::DateTime, date_time_format);
        Self { date_default_kind, default_date, time_default_kind, default_time, date_time_format, language }
    }
}

impl From<PromptDateTimeConfig> for SavedDateTimeConfig {
    fn from(config: PromptDateTimeConfig) -> Self {
        let PromptDateTimeConfig { date_default_kind, default_date, time_default_kind, default_time, date_time_format, language } = config;
        Self { date_default_kind, default_date, time_default_kind, default_time, date_time_format, language, tokens: SavedTokens::Moment }
    }
}

impl Default for PromptDateTimeConfig {
    /// Creates a date-time prompt using an ISO-like date and 24-hour time format.
    fn default() -> Self {
        Self {
            date_default_kind: PromptDateDefaultKind::TypeIn,
            default_date: None,
            time_default_kind: PromptTimeDefaultKind::TypeIn,
            default_time: None,
            date_time_format: default_date_time_format(),
            language: None,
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

#[cfg(test)]
mod tests {
    use super::*;

    /// A saved prompt that does not say which tokens it uses is from before they changed. It is converted only once.
    #[test]
    fn old_formats_are_converted_when_they_are_read() {
        let old = [
            r#"{"kind":"time","default_value":"3:20 PM","time_format":"h:mm aa"}"#,
            r#"{"kind":"date","date_format":"D de M de YYYY"}"#,
            r#"{"kind":"date_time","default_time":"03:20 pm","date_time_format":"YYYY-MM-DDThh:mm a"}"#,
            r#"{"kind":"time"}"#,
        ];
        let new = ["h:mm A", "D [de] M [de] YYYY", "YYYY-MM-DD[T]hh:mm a", "HH:mm:ss"];
        for (old, new) in old.into_iter().zip(new) {
            let read: PromptDataType = serde_json::from_str(old).unwrap();
            let format = match &read {
                PromptDataType::Date(config) => &config.date_format,
                PromptDataType::Time(config) => &config.time_format,
                PromptDataType::DateTime(config) => &config.date_time_format,
                _ => unreachable!(),
            };
            assert_eq!(format, new);
            let again: PromptDataType = serde_json::from_str(&serde_json::to_string(&read).unwrap()).unwrap();
            assert_eq!(again, read);
        }
        // In the new tokens this is am or pm twice.
        let new: PromptTimeConfig = serde_json::from_str(r#"{"time_format":"h aa","tokens":"moment"}"#).unwrap();
        assert_eq!(new.time_format, "h aa");
    }

    /// Without a language, the names are those of the computer that the report is used on, as they always were.
    #[test]
    fn older_prompts_have_no_language_and_a_typed_time() {
        for tokens in ["", r#","tokens":"moment""#] {
            let date: PromptDateConfig = serde_json::from_str(&format!(r#"{{"date_format":"MMMM"{tokens}}}"#)).unwrap();
            assert_eq!(date.language, None);
            let time: PromptTimeConfig = serde_json::from_str(&format!(r#"{{"time_format":"h:mm"{tokens}}}"#)).unwrap();
            assert_eq!((time.language, time.default_kind), (None, PromptTimeDefaultKind::TypeIn));
            let both: PromptDateTimeConfig = serde_json::from_str(&format!(r#"{{"default_time":"09:00:00"{tokens}}}"#)).unwrap();
            assert_eq!((both.language, both.time_default_kind), (None, PromptTimeDefaultKind::TypeIn));
        }
        let german = PromptDateConfig { language: Some("de".into()), ..PromptDateConfig::default() };
        let saved = serde_json::to_string(&german).unwrap();
        assert_eq!(serde_json::from_str::<PromptDateConfig>(&saved).unwrap(), german);
    }
}
