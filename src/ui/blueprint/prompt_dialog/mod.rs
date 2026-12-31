//! Blueprint-backed prompt dialog widgets.
//!
//! This module will host the reusable runtime prompt shell and the
//! type-specific prompt input widgets that the shell inserts on the fly.

pub(crate) mod date_prompt_input;
pub(crate) mod date_time_prompt_input;
pub(crate) mod number_prompt_input;
pub(crate) mod predefined_values_prompt_input;
pub(crate) mod prompt_dialog_shell;
pub(crate) mod scheduled_values;
pub(crate) mod string_prompt_input;
pub(crate) mod time_prompt_input;

pub(crate) use prompt_dialog_shell::AkhPromptDialogShell;

use crate::formatting::moment::without_marks;
use crate::prompt_format::PromptFormat;

// Re-export widget types for the wrapper enum
pub(crate) use date_prompt_input::AkhDatePromptInput;
pub(crate) use date_time_prompt_input::AkhDateTimePromptInput;
pub(crate) use number_prompt_input::AkhNumberPromptInput;
pub(crate) use predefined_values_prompt_input::AkhPredefinedValuesPromptInput;
pub(crate) use string_prompt_input::AkhStringPromptInput;
pub(crate) use time_prompt_input::AkhTimePromptInput;

/// Trait for prompt widgets that can report validity and content changes.
pub(crate) trait PromptWidgetValidity {
    /// Returns whether the widget's current value is valid.
    fn is_valid(&self) -> bool;

    /// Returns the current value as a string.
    fn value(&self) -> String;

    /// Connects a callback for validity changes.
    fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F);

    /// Connects a callback for content changes.
    fn connect_content_changed<F: Fn() + 'static>(&self, callback: F);
}

/// Enum wrapper for all prompt widget types to enable trait objects.
#[derive(Clone)]
pub(crate) enum PromptWidgetWrapper {
    String(AkhStringPromptInput),
    Number(AkhNumberPromptInput),
    Date(AkhDatePromptInput),
    Time(AkhTimePromptInput),
    DateTime(AkhDateTimePromptInput),
    PredefinedValues(AkhPredefinedValuesPromptInput),
}

impl PromptWidgetWrapper {
    /// Returns the current value as the query gets it.
    pub(crate) fn value(&self) -> String {
        match self {
            PromptWidgetWrapper::String(w) => w.value(),
            PromptWidgetWrapper::Number(w) => w.value(),
            PromptWidgetWrapper::Date(w) => w.value(),
            PromptWidgetWrapper::Time(w) => w.value(),
            PromptWidgetWrapper::DateTime(w) => w.value(),
            PromptWidgetWrapper::PredefinedValues(w) => w.value(),
        }
    }

    /// Returns whether the widget's current value is valid.
    pub(crate) fn is_valid(&self) -> bool {
        match self {
            PromptWidgetWrapper::String(w) => w.is_valid(),
            PromptWidgetWrapper::Number(w) => w.is_valid(),
            PromptWidgetWrapper::Date(w) => w.is_valid(),
            PromptWidgetWrapper::Time(w) => w.is_valid(),
            PromptWidgetWrapper::DateTime(w) => w.is_valid(),
            PromptWidgetWrapper::PredefinedValues(w) => w.is_valid(),
        }
    }

    /// Connects a callback for validity changes.
    pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        match self {
            PromptWidgetWrapper::String(w) => w.connect_validity_changed_listener(callback),
            PromptWidgetWrapper::Number(w) => w.connect_validity_changed_listener(callback),
            PromptWidgetWrapper::Date(w) => w.connect_validity_changed_listener(callback),
            PromptWidgetWrapper::Time(w) => w.connect_validity_changed_listener(callback),
            PromptWidgetWrapper::DateTime(w) => w.connect_validity_changed_listener(callback),
            PromptWidgetWrapper::PredefinedValues(w) => {
                w.connect_validity_changed_listener(callback)
            }
        }
    }

    /// Connects a callback for content changes.
    pub(crate) fn connect_content_changed<F: Fn() + 'static>(&self, callback: F) {
        match self {
            PromptWidgetWrapper::String(w) => w.connect_content_changed_listener(callback),
            PromptWidgetWrapper::Number(w) => w.connect_content_changed_listener(callback),
            PromptWidgetWrapper::Date(w) => w.connect_content_changed_listener(callback),
            PromptWidgetWrapper::Time(w) => w.connect_content_changed_listener(callback),
            PromptWidgetWrapper::DateTime(w) => w.connect_content_changed_listener(callback),
            PromptWidgetWrapper::PredefinedValues(w) => {
                w.connect_content_changed_listener(callback)
            }
        }
    }
}

/// What to say below a date or time besides an error: what the query gets when that is not what was typed, or what the
/// format looks like in a language that is not the one of this computer.
fn format_hint(format: &PromptFormat, text: &str) -> Option<String> {
    let text = text.trim();
    match format.read(text) {
        Ok((_, spelled)) if spelled != without_marks(text) => Some(format!("Will be used as: {}", format.in_sentence(&spelled))),
        // The error has an example.
        Err(_) if !text.is_empty() => None,
        _ => format.foreign_language().map(|language| format!("Example in {}: {}", language.english, format.example())),
    }
}

/// The text to start with for a default that was typed in the settings of the prompt.
fn typed_default(format: &PromptFormat, default: Option<&str>) -> Option<String> {
    let default = default.map(str::trim).filter(|default| !default.is_empty())?;
    Some(format.read_default(default).map_or_else(|_| default.to_string(), |(_, spelled)| spelled))
}

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::*;
    use crate::prompt_format::PromptFormatKind;
    use crate::state::{PromptDateConfig, PromptDateDefaultKind, PromptDateTimeConfig, PromptTimeConfig};

    /// The prompt window and the scheduler read the answers here, so names must already be spelled as the format does.
    #[gtk::test]
    fn answers_are_spelled_as_their_format_writes_them() {
        let default_kind = PromptDateDefaultKind::TypeIn;
        let date = PromptDateConfig { default_kind, default_value: None, date_format: "MMMM".into(), ..PromptDateConfig::default() };
        let arabic = PromptDateConfig { date_format: "L".into(), language: Some("ar".into()), ..PromptDateConfig::default() };
        let time = PromptTimeConfig { default_value: None, time_format: "h:mm A".into(), ..PromptTimeConfig::default() };
        let date_time = PromptDateTimeConfig {
            date_default_kind: default_kind,
            default_date: None,
            default_time: None,
            date_time_format: "D MMM YYYY h:mm a".into(),
            ..PromptDateTimeConfig::default()
        };
        for (input, value) in [
            (PromptWidgetWrapper::Date(AkhDatePromptInput::from_config(&date, Some("january"))), "January"),
            (PromptWidgetWrapper::Time(AkhTimePromptInput::from_config(&time, Some("11:05 pm"))), "11:05 PM"),
            (
                PromptWidgetWrapper::DateTime(AkhDateTimePromptInput::from_config(&date_time, Some("5 MAR 2026 3:20 PM"))),
                "5 Mar 2026 3:20 pm",
            ),
            (PromptWidgetWrapper::Date(AkhDatePromptInput::from_config(&date, Some("Marsh"))), "Marsh"),
            // The box has marks for the direction of the text, but the query does not get them.
            (PromptWidgetWrapper::Date(AkhDatePromptInput::from_config(&arabic, Some("29/12/2026"))), "29/12/2026"),
        ] {
            assert_eq!(input.value(), value);
        }
    }

    #[test]
    fn hints_tell_what_the_query_gets() {
        let format = |format, language| PromptFormat::new(PromptFormatKind::Date, format, language).unwrap();
        let other = if crate::formatting::languages::system().code == "de" { "fr" } else { "de" };
        assert_eq!(format_hint(&format("MMMM", Some("de")), "january").as_deref(), Some("Will be used as: Januar"));
        assert!(format_hint(&format("MMMM", Some(other)), "").unwrap().starts_with("Example in "));
        assert_eq!(format_hint(&format("MMMM", Some(other)), "nothing"), None);
        assert_eq!(format_hint(&format("L", Some("ar")), "29/\u{200f}12/\u{200f}2026").filter(|hint| hint.starts_with("Will")), None);
        assert_eq!(format_hint(&format("MMMM", None), ""), None);
        assert_eq!(format_hint(&format("YYYY-MM-DD", Some(other)), "2026-01-05"), None);
    }
}
