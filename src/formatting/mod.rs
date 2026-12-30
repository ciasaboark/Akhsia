//! The single path that turns a query result cell into the text shown to the user.
//!
//! Table Layout builds a [`ColumnFormatter`] from the application defaults alone. Page Layout
//! builds one from the same defaults plus the column's own overrides. Formatting only changes
//! presentation: the cell's raw text is never modified.
//!
//! Template syntax is documented in `docs/data-format-templates.md`.

pub(crate) mod currency;
pub(crate) mod duration;
pub(crate) mod infer;
pub(crate) mod languages;
pub(crate) mod moment;
pub(crate) mod number_template;

use std::borrow::Cow;

use serde::{Deserialize, Serialize};

use crate::app_settings::NullDisplayMode;
use currency::find_currency;
use duration::{DurationTemplate, DurationUnit, parse_duration};
pub(crate) use moment::current_date_text;
pub(crate) use moment::parse_temporal;
use moment::{DateTimeParts, MomentPattern};
use number_template::{Decimal, NumberTemplate};

/// What kind of values a column holds.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum DataKind {
    /// Nothing is known; values are inspected instead.
    #[default]
    Unknown,
    Number,
    Date,
    Time,
    DateTime,
    Duration,
    Boolean,
    Text,
}

// ---------------------------------------------------------------------------------------------
// Numbers
// ---------------------------------------------------------------------------------------------

/// How a number format treats the value.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum NumberMode {
    /// Keep the original text.
    #[default]
    AsIs,
    /// A plain number written with the template.
    Number,
    /// A number with the chosen currency's symbol.
    Currency,
    /// A fraction shown as a percentage (0.25 becomes 25%).
    Percentage,
    /// Seconds since 1970-01-01 UTC, shown as a date and time.
    EpochSeconds,
    /// Milliseconds since 1970-01-01 UTC, shown as a date and time.
    EpochMilliseconds,
}

impl NumberMode {
    /// Whether the number is a point in time, which the pattern and the time zone decide how to show.
    pub(crate) fn is_epoch(self) -> bool {
        matches!(self, Self::EpochSeconds | Self::EpochMilliseconds)
    }
}

/// Number formatting: a mode plus the template and currency it uses.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct NumberFormat {
    pub(crate) mode: NumberMode,
    /// Template for the digits, separators and any literal text.
    pub(crate) template: String,
    /// ISO code of the currency used by [`NumberMode::Currency`].
    pub(crate) currency: String,
    /// The time zone an epoch value is shown in, as its IANA name; empty is the computer's own.
    pub(crate) timezone: String,
    /// The Moment pattern an epoch value is written with.
    pub(crate) pattern: String,
}

impl Default for NumberFormat {
    fn default() -> Self {
        Self {
            mode: NumberMode::AsIs,
            template: "#,##0.00".to_string(),
            currency: "USD".to_string(),
            timezone: String::new(),
            pattern: DEFAULT_EPOCH_PATTERN.to_string(),
        }
    }
}

/// The pattern an epoch value starts out with.
pub(crate) const DEFAULT_EPOCH_PATTERN: &str = "YYYY-MM-DD HH:mm:ss";

/// A time zone an epoch value is shown in.
#[derive(Clone, Debug, PartialEq, Eq)]
enum EpochZone {
    Named(chrono_tz::Tz),
    Fixed(i32),
}

impl EpochZone {
    /// Reads a zone name; empty is the computer's own zone, looked up now.
    fn parse(name: &str) -> Result<Self, String> {
        use crate::scheduler::recurrence::ScheduleTimezone;
        let zone = if name.trim().is_empty() { ScheduleTimezone::local() } else { ScheduleTimezone::parse(name.trim())? };
        Ok(match zone {
            ScheduleTimezone::Named(zone) => Self::Named(zone),
            ScheduleTimezone::Fixed(offset) => Self::Fixed(offset),
            // A zone the bundled rules do not know: its offset now is the best there is.
            ScheduleTimezone::System(zone) => {
                Self::Fixed(i32::try_from(relm4::gtk::glib::DateTime::now(&zone).map_or(0, |now| now.utc_offset().as_seconds())).unwrap_or(0))
            }
        })
    }

    /// Returns the date and time at a moment, as the pieces a pattern writes.
    fn parts(&self, seconds: i64, millis: u32) -> Option<DateTimeParts> {
        use chrono::{Datelike, Offset, TimeZone, Timelike};
        let (offset, zone_name, local) = match self {
            Self::Named(zone) => {
                let moment = zone.timestamp_opt(seconds, 0).single()?;
                (moment.offset().fix().local_minus_utc(), moment.format("%Z").to_string(), moment.naive_local())
            }
            Self::Fixed(offset) => {
                let zone = chrono::FixedOffset::east_opt(*offset)?;
                let moment = zone.timestamp_opt(seconds, 0).single()?;
                (*offset, moment.format("%:z").to_string(), moment.naive_local())
            }
        };
        Some(DateTimeParts {
            year: local.year(),
            month: local.month(),
            day: local.day(),
            hour: local.hour(),
            minute: local.minute(),
            second: local.second(),
            millis,
            offset_minutes: Some(offset / 60),
            zone_name: Some(zone_name),
            has_date: true,
            has_time: true,
        })
    }
}

impl NumberFormat {
    /// The template a mode starts with.
    pub(crate) fn default_template(mode: NumberMode, currency: &str) -> String {
        match mode {
            NumberMode::Percentage => "0.00%".to_string(),
            NumberMode::Currency => find_currency(currency).map_or("#,##0.00", |currency| currency.template).to_string(),
            NumberMode::AsIs | NumberMode::Number | NumberMode::EpochSeconds | NumberMode::EpochMilliseconds => "#,##0.00".to_string(),
        }
    }

    /// Checks that the format can be used; the error says why it cannot.
    pub(crate) fn validate(&self) -> Result<(), String> {
        self.compile().map(|_| ())
    }

    fn compile(&self) -> Result<CompiledNumber, String> {
        let (template, shift) = match self.mode {
            NumberMode::AsIs => return Ok(CompiledNumber::AsIs),
            NumberMode::EpochSeconds | NumberMode::EpochMilliseconds => {
                return Ok(CompiledNumber::Epoch {
                    pattern: MomentPattern::parse(&self.pattern)?,
                    zone: EpochZone::parse(&self.timezone)?,
                    milliseconds: self.mode == NumberMode::EpochMilliseconds,
                });
            }
            NumberMode::Number => (NumberTemplate::parse(&self.template)?, 0),
            NumberMode::Percentage => (NumberTemplate::parse(&self.template)?, 2),
            NumberMode::Currency => {
                let currency = find_currency(&self.currency).ok_or_else(|| format!("unknown currency {}", self.currency))?;
                (NumberTemplate::parse(&self.template)?.with_symbol(currency.symbol, currency.suffix, currency.spaced), 0)
            }
        };
        Ok(CompiledNumber::Template { template, shift })
    }
}

#[derive(Clone, Debug, Default)]
enum CompiledNumber {
    #[default]
    AsIs,
    Template { template: NumberTemplate, shift: usize },
    /// A number that is a moment in time.
    Epoch { pattern: MomentPattern, zone: EpochZone, milliseconds: bool },
}

impl CompiledNumber {
    fn apply(&self, text: &str) -> Option<String> {
        match self {
            Self::AsIs => None,
            Self::Template { template, shift } => {
                let value = Decimal::parse(text)?;
                Some(template.format(&value.shift_left_point(*shift)))
            }
            Self::Epoch { pattern, zone, milliseconds } => {
                let value = text.trim().parse::<f64>().ok().filter(|value| value.is_finite())?;
                // Whole seconds and the milliseconds left over, rounding toward the earlier moment.
                let total_millis = if *milliseconds { value.floor() } else { (value * 1000.0).floor() };
                let seconds = (total_millis / 1000.0).floor();
                let millis = (total_millis - seconds * 1000.0) as u32;
                if !(-62_135_596_800.0..=253_402_300_799.0).contains(&seconds) {
                    return None;
                }
                pattern.format(&zone.parts(seconds as i64, millis)?)
            }
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Dates, times and date-times
// ---------------------------------------------------------------------------------------------

/// Which temporal type a format is for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum TemporalKind {
    Date,
    Time,
    DateTime,
}

impl TemporalKind {
    /// The Moment pattern that follows the user's locale for this kind.
    pub(crate) fn system_pattern(self) -> &'static str {
        match self {
            Self::Date => "L",
            Self::Time => "LTS",
            Self::DateTime => "L LTS",
        }
    }
}

/// Patterns offered in the date preset list.
pub(crate) const DATE_PRESETS: &[&str] = &["MM/DD/YYYY", "DD/MM/YYYY", "YYYY-MM-DD", "MMM D, YYYY", "MMMM D, YYYY"];
/// Patterns offered in the time preset list.
pub(crate) const TIME_PRESETS: &[&str] = &["HH:mm", "HH:mm:ss", "h:mm A", "h:mm:ss A"];
/// Patterns offered in the date-time preset list.
pub(crate) const DATE_TIME_PRESETS: &[&str] =
    &["YYYY-MM-DD HH:mm:ss", "MM/DD/YYYY h:mm A", "YYYY-MM-DD[T]HH:mm:ssZ", "MMM D, YYYY h:mm A"];

/// Date, time or date-time formatting.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub(crate) enum TemporalFormat {
    /// Follow the user's locale.
    #[default]
    System,
    /// One of the offered patterns.
    Preset { pattern: String },
    /// A pattern the user typed.
    Custom { pattern: String },
}

impl TemporalFormat {
    /// Checks that the format can be used; the error says why it cannot.
    pub(crate) fn validate(&self, kind: TemporalKind) -> Result<(), String> {
        self.compile(kind).map(|_| ())
    }

    fn compile(&self, kind: TemporalKind) -> Result<MomentPattern, String> {
        match self {
            Self::System => MomentPattern::parse(kind.system_pattern()),
            Self::Preset { pattern } | Self::Custom { pattern } => MomentPattern::parse(pattern),
        }
    }
}

#[derive(Clone, Debug)]
struct CompiledTemporal {
    kind: TemporalKind,
    pattern: MomentPattern,
}

impl CompiledTemporal {
    fn apply(&self, text: &str) -> Option<String> {
        let parts = parse_temporal(text)?;
        let usable = match self.kind {
            TemporalKind::Date | TemporalKind::DateTime => parts.has_date,
            TemporalKind::Time => parts.has_time,
        };
        usable.then(|| self.pattern.format(&parts)).flatten()
    }
}

// ---------------------------------------------------------------------------------------------
// Durations
// ---------------------------------------------------------------------------------------------

/// How a duration format treats the value.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum DurationMode {
    #[default]
    AsIs,
    Preset,
    Custom,
}

/// Duration formatting.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct DurationFormat {
    pub(crate) mode: DurationMode,
    pub(crate) template: String,
    /// What a plain number in the column counts.
    pub(crate) source_unit: DurationUnit,
}

impl Default for DurationFormat {
    fn default() -> Self {
        Self { mode: DurationMode::AsIs, template: "hh:mm:ss".to_string(), source_unit: DurationUnit::Seconds }
    }
}

impl DurationFormat {
    /// Checks that the format can be used; the error says why it cannot.
    pub(crate) fn validate(&self) -> Result<(), String> {
        self.compile().map(|_| ())
    }

    fn compile(&self) -> Result<CompiledDuration, String> {
        match self.mode {
            DurationMode::AsIs => Ok(CompiledDuration::AsIs),
            DurationMode::Preset | DurationMode::Custom => {
                Ok(CompiledDuration::Template { template: DurationTemplate::parse(&self.template)?, unit: self.source_unit })
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
enum CompiledDuration {
    #[default]
    AsIs,
    Template { template: DurationTemplate, unit: DurationUnit },
}

impl CompiledDuration {
    fn apply(&self, text: &str) -> Option<String> {
        match self {
            Self::AsIs => None,
            Self::Template { template, unit } => Some(template.format(parse_duration(text, *unit)?.millis)),
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Booleans and strings
// ---------------------------------------------------------------------------------------------

/// Boolean formatting.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub(crate) enum BooleanFormat {
    #[default]
    AsIs,
    TrueFalse,
    YesNo,
    Custom { true_label: String, false_label: String },
}

impl BooleanFormat {
    /// Checks that the format can be used; the error says why it cannot.
    pub(crate) fn validate(&self) -> Result<(), String> {
        match self {
            Self::Custom { true_label, false_label } if true_label.is_empty() || false_label.is_empty() => {
                Err("both labels must be filled in".to_string())
            }
            _ => Ok(()),
        }
    }

    fn apply(&self, text: &str) -> Option<String> {
        let labels = match self {
            Self::AsIs => return None,
            Self::TrueFalse => ("True", "False"),
            Self::YesNo => ("Yes", "No"),
            Self::Custom { true_label, false_label } => (true_label.as_str(), false_label.as_str()),
        };
        let value = infer::parse_boolean(text)?;
        Some(if value { labels.0 } else { labels.1 }.to_string())
    }
}

/// How the case of text is changed.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub(crate) enum StringCase {
    #[default]
    AsIs,
    Upper,
    Lower,
    Title,
}

/// String formatting: a case change and, independently, trimming.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(default)]
pub(crate) struct StringFormat {
    pub(crate) case: StringCase,
    pub(crate) trim: bool,
}

impl StringFormat {
    fn apply<'a>(&self, text: &'a str) -> Cow<'a, str> {
        let text = if self.trim { text.trim() } else { text };
        match self.case {
            StringCase::AsIs => Cow::Borrowed(text),
            StringCase::Upper => Cow::Owned(text.to_uppercase()),
            StringCase::Lower => Cow::Owned(text.to_lowercase()),
            StringCase::Title => Cow::Owned(title_case(text)),
        }
    }
}

/// Capitalizes the first letter of each word and lowercases the rest.
fn title_case(text: &str) -> String {
    let mut output = String::with_capacity(text.len());
    let mut start_of_word = true;
    for ch in text.chars() {
        if ch.is_alphanumeric() {
            if start_of_word {
                output.extend(ch.to_uppercase());
            } else {
                output.extend(ch.to_lowercase());
            }
            start_of_word = false;
        } else {
            output.push(ch);
            start_of_word = !(ch == '\'' || ch == '’');
        }
    }
    output
}

// ---------------------------------------------------------------------------------------------
// Settings and column overrides
// ---------------------------------------------------------------------------------------------

/// The application's default formats, one per data type.
///
/// Reading is forgiving: a format this build does not understand (written by a newer build, or
/// edited by hand) is replaced by the built-in default for that type instead of failing, so one
/// unknown value never loses the rest of the preferences file.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
pub(crate) struct FormatSettings {
    pub(crate) numbers: NumberFormat,
    pub(crate) dates: TemporalFormat,
    pub(crate) times: TemporalFormat,
    pub(crate) date_times: TemporalFormat,
    pub(crate) durations: DurationFormat,
    pub(crate) booleans: BooleanFormat,
    pub(crate) strings: StringFormat,
    /// How SQL null is shown.
    pub(crate) null_display: NullDisplayMode,
}

/// Reads one field of a JSON object, or the type's default when it is missing or not understood.
fn lenient_field<T: serde::de::DeserializeOwned + Default>(
    object: &serde_json::Map<String, serde_json::Value>,
    name: &str,
) -> T {
    object.get(name).and_then(|value| serde_json::from_value(value.clone()).ok()).unwrap_or_default()
}

impl<'de> Deserialize<'de> for FormatSettings {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        let Some(object) = value.as_object() else {
            return Ok(Self::default());
        };
        Ok(Self {
            numbers: lenient_field(object, "numbers"),
            dates: lenient_field(object, "dates"),
            times: lenient_field(object, "times"),
            date_times: lenient_field(object, "date_times"),
            durations: lenient_field(object, "durations"),
            booleans: lenient_field(object, "booleans"),
            strings: lenient_field(object, "strings"),
            null_display: lenient_field(object, "null_display"),
        })
    }
}

/// The data type and format a Page Layout column asks for.
///
/// `None` as a format means "Default": use the application setting for the type.
///
/// Reading is forgiving, because a report may come from a newer build or have been edited: a data
/// type this build does not know is read as `Autodetect`, and a format it does not understand is
/// read as `None` (Default) on the data type it was saved with. Neither is an error.
#[derive(Clone, Debug, Default, Eq, PartialEq, Serialize)]
#[serde(tag = "data_type", rename_all = "snake_case")]
pub(crate) enum ColumnDataFormatV1 {
    /// Use column metadata, or the values, to pick the type.
    #[default]
    Autodetect,
    Number {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<NumberFormat>,
    },
    Date {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<TemporalFormat>,
    },
    Time {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<TemporalFormat>,
    },
    DateTime {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<TemporalFormat>,
    },
    Duration {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<DurationFormat>,
    },
    Boolean {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<BooleanFormat>,
    },
    String {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        format: Option<StringFormat>,
    },
}

impl<'de> Deserialize<'de> for ColumnDataFormatV1 {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = serde_json::Value::deserialize(deserializer)?;
        Ok(Self::from_lenient_json(&value))
    }
}

impl ColumnDataFormatV1 {
    /// Reads a saved column format without ever failing; see the type's documentation.
    fn from_lenient_json(value: &serde_json::Value) -> Self {
        let Some(object) = value.as_object() else {
            return Self::Autodetect;
        };
        // A format object that has none of the format's fields is not something this build
        // understands, so it reads as Default rather than as a format with every field defaulted.
        fn format<F: serde::de::DeserializeOwned>(
            object: &serde_json::Map<String, serde_json::Value>,
            known_fields: &[&str],
        ) -> Option<F> {
            // Formats are objects; serde would also read an empty array as a default struct.
            let value = object.get("format")?;
            let fields = value.as_object()?;
            if !known_fields.iter().any(|field| fields.contains_key(*field)) {
                return None;
            }
            serde_json::from_value(value.clone()).ok()
        }
        match object.get("data_type").and_then(serde_json::Value::as_str) {
            Some("number") => Self::Number { format: format(object, &["mode", "template", "currency"]) },
            Some("date") => Self::Date { format: format(object, &["mode"]) },
            Some("time") => Self::Time { format: format(object, &["mode"]) },
            Some("date_time") => Self::DateTime { format: format(object, &["mode"]) },
            Some("duration") => Self::Duration { format: format(object, &["mode", "template", "source_unit"]) },
            Some("boolean") => Self::Boolean { format: format(object, &["mode"]) },
            Some("string") => Self::String { format: format(object, &["case", "trim"]) },
            _ => Self::Autodetect,
        }
    }

    /// True for the default, which is not written to files.
    pub(crate) fn is_autodetect(&self) -> bool {
        matches!(self, Self::Autodetect)
    }

    /// The type this column explicitly asks for, if any.
    pub(crate) fn explicit_kind(&self) -> Option<DataKind> {
        Some(match self {
            Self::Autodetect => return None,
            Self::Number { .. } => DataKind::Number,
            Self::Date { .. } => DataKind::Date,
            Self::Time { .. } => DataKind::Time,
            Self::DateTime { .. } => DataKind::DateTime,
            Self::Duration { .. } => DataKind::Duration,
            Self::Boolean { .. } => DataKind::Boolean,
            Self::String { .. } => DataKind::Text,
        })
    }
}

// ---------------------------------------------------------------------------------------------
// The formatter
// ---------------------------------------------------------------------------------------------

/// The application's current default formats, for drawing code that has no settings handle.
///
/// Only the outermost draw and measure entry points read this; everything below them gets the
/// settings as an argument, so the formatting code itself stays free of global state.
static APP_FORMATS: std::sync::RwLock<Option<FormatSettings>> = std::sync::RwLock::new(None);

/// Records the application's default formats. Call at startup and whenever they change.
pub(crate) fn set_app_formats(settings: FormatSettings) {
    if let Ok(mut current) = APP_FORMATS.write() {
        *current = Some(settings);
    }
}

/// Returns the application's current default formats (the built-in defaults until set).
pub(crate) fn app_formats() -> FormatSettings {
    APP_FORMATS.read().ok().and_then(|current| current.clone()).unwrap_or_default()
}

/// How much of a moment is told in [`clock_text`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ClockText {
    /// The time of day.
    Time,
    /// The date and time of a moment in the current year.
    DateThisYear,
    /// The date and time of a moment in another year.
    Date,
    /// The date and time to the second.
    Full,
}

/// Writes a moment for the app's own messages, in the format the user chose for times, or for dates with times. Where
/// none was chosen it follows the locale, as briefly as `style` allows.
pub(crate) fn clock_text(at: &chrono::DateTime<chrono::Local>, style: ClockText) -> String {
    use chrono::{Datelike, Timelike};
    let formats = app_formats();
    let (format, brief) = match style {
        ClockText::Time => (formats.times, "LT"),
        ClockText::DateThisYear => (formats.date_times, "MMM D, LT"),
        ClockText::Date => (formats.date_times, "MMM D, YYYY, LT"),
        ClockText::Full => (formats.date_times, TemporalKind::DateTime.system_pattern()),
    };
    let parts = DateTimeParts {
        year: at.year(),
        month: at.month(),
        day: at.day(),
        hour: at.hour(),
        minute: at.minute(),
        second: at.second(),
        millis: at.timestamp_subsec_millis(),
        offset_minutes: Some(at.offset().local_minus_utc() / 60),
        zone_name: None,
        has_date: true,
        has_time: true,
    };
    let chosen = match &format {
        TemporalFormat::System => None,
        TemporalFormat::Preset { pattern } | TemporalFormat::Custom { pattern } => MomentPattern::parse(pattern).ok(),
    };
    chosen.or_else(|| MomentPattern::parse(brief).ok()).and_then(|pattern| pattern.format(&parts)).unwrap_or_default()
}

/// Everything needed to format the cells of one column, resolved once and reused for every cell.
#[derive(Clone, Debug)]
pub(crate) struct ColumnFormatter {
    kind: DataKind,
    null_display: NullDisplayMode,
    number: CompiledNumber,
    temporal: Option<CompiledTemporal>,
    duration: CompiledDuration,
    boolean: BooleanFormat,
    string: StringFormat,
}

impl ColumnFormatter {
    /// Resolves the formatter for one column.
    ///
    /// * `app` – the application's default formats.
    /// * `overrides` – the column's own data type and formats; `None` for Table Layout.
    /// * `metadata` – the type reported by the database, [`DataKind::Unknown`] when not known.
    /// * `samples` – the column's non-null values, used to infer the type when nothing else says.
    ///
    /// For each type the format is the column's own if it is valid, else the application's if it
    /// is valid, else the built-in default.
    pub(crate) fn resolve<'a>(
        app: &FormatSettings,
        overrides: Option<&ColumnDataFormatV1>,
        metadata: DataKind,
        samples: impl Iterator<Item = &'a str>,
    ) -> Self {
        let overrides = overrides.unwrap_or(&ColumnDataFormatV1::Autodetect);
        let kind = match overrides.explicit_kind() {
            Some(kind) => kind,
            None if metadata != DataKind::Unknown => metadata,
            None => infer::infer_kind(samples),
        };
        let builtin = FormatSettings::default();
        let local_number = match overrides {
            ColumnDataFormatV1::Number { format } => format.as_ref(),
            _ => None,
        };
        let local_duration = match overrides {
            ColumnDataFormatV1::Duration { format } => format.as_ref(),
            _ => None,
        };
        let local_boolean = match overrides {
            ColumnDataFormatV1::Boolean { format } => format.as_ref(),
            _ => None,
        };
        let local_string = match overrides {
            ColumnDataFormatV1::String { format } => format.as_ref(),
            _ => None,
        };
        let local_temporal = match overrides {
            ColumnDataFormatV1::Date { format }
            | ColumnDataFormatV1::Time { format }
            | ColumnDataFormatV1::DateTime { format } => format.as_ref(),
            _ => None,
        };
        let temporal = match kind {
            DataKind::Date => Some((TemporalKind::Date, &app.dates, &builtin.dates)),
            DataKind::Time => Some((TemporalKind::Time, &app.times, &builtin.times)),
            DataKind::DateTime => Some((TemporalKind::DateTime, &app.date_times, &builtin.date_times)),
            _ => None,
        }
        .and_then(|(temporal_kind, app_format, builtin_format)| {
            [local_temporal, Some(app_format), Some(builtin_format)]
                .into_iter()
                .flatten()
                .find_map(|format| format.compile(temporal_kind).ok())
                .map(|pattern| CompiledTemporal { kind: temporal_kind, pattern })
        });
        Self {
            kind,
            null_display: app.null_display,
            number: [local_number, Some(&app.numbers), Some(&builtin.numbers)]
                .into_iter()
                .flatten()
                .find_map(|format| format.compile().ok())
                .unwrap_or_default(),
            temporal,
            duration: [local_duration, Some(&app.durations), Some(&builtin.durations)]
                .into_iter()
                .flatten()
                .find_map(|format| format.compile().ok())
                .unwrap_or_default(),
            boolean: [local_boolean, Some(&app.booleans), Some(&builtin.booleans)]
                .into_iter()
                .flatten()
                .find(|format| format.validate().is_ok())
                .cloned()
                .unwrap_or_default(),
            string: local_string.unwrap_or(&app.strings).clone(),
        }
    }

    /// The kind of values the column was resolved to.
    #[cfg(test)]
    pub(crate) fn kind(&self) -> DataKind {
        self.kind
    }

    /// The text shown for one cell. `None` is SQL null.
    ///
    /// A value that does not fit the resolved type is shown as it came, so one stray value in a
    /// column never loses data.
    pub(crate) fn text<'a>(&self, cell: Option<&'a str>) -> Cow<'a, str> {
        let Some(raw) = cell else {
            return match self.null_display {
                NullDisplayMode::LiteralNull => Cow::Borrowed("NULL"),
                NullDisplayMode::Blank => Cow::Borrowed(""),
            };
        };
        let formatted = match self.kind {
            DataKind::Number => self.number.apply(raw),
            DataKind::Date | DataKind::Time | DataKind::DateTime => self.temporal.as_ref().and_then(|temporal| temporal.apply(raw)),
            DataKind::Duration => self.duration.apply(raw),
            DataKind::Boolean => self.boolean.apply(raw),
            DataKind::Text => return self.string.apply(raw),
            DataKind::Unknown => None,
        };
        formatted.map_or(Cow::Borrowed(raw), Cow::Owned)
    }
}

#[cfg(test)]
mod integration_tests;
#[cfg(test)]
mod tests;
