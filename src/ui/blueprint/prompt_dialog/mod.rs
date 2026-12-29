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

#[cfg(test)]
mod tests {
    use relm4::gtk;

    use super::*;
    use crate::state::{PromptDateConfig, PromptDateDefaultKind, PromptDateTimeConfig, PromptTimeConfig};

    /// The prompt window and the scheduler read the answers here, so names must already be spelled as the format does.
    #[gtk::test]
    fn answers_are_spelled_as_their_format_writes_them() {
        let default_kind = PromptDateDefaultKind::TypeIn;
        let date = PromptDateConfig { default_kind: default_kind.clone(), default_value: None, date_format: "MMMM".into() };
        let time = PromptTimeConfig { default_value: None, time_format: "h:mm A".into() };
        let date_time = PromptDateTimeConfig {
            date_default_kind: default_kind,
            default_date: None,
            default_time: None,
            date_time_format: "D MMM YYYY h:mm a".into(),
        };
        for (input, value) in [
            (PromptWidgetWrapper::Date(AkhDatePromptInput::from_config(&date, Some("january"))), "January"),
            (PromptWidgetWrapper::Time(AkhTimePromptInput::from_config(&time, Some("11:05 pm"))), "11:05 PM"),
            (
                PromptWidgetWrapper::DateTime(AkhDateTimePromptInput::from_config(&date_time, Some("5 MAR 2026 3:20 PM"))),
                "5 Mar 2026 3:20 pm",
            ),
            (PromptWidgetWrapper::Date(AkhDatePromptInput::from_config(&date, Some("Marsh"))), "Marsh"),
        ] {
            assert_eq!(input.value(), value);
        }
    }
}
