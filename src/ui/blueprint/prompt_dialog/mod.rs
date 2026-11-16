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
    /// Returns the current value as a string.
    pub(crate) fn value(&self) -> String {
        match self {
            PromptWidgetWrapper::String(w) => w.raw_value(),
            PromptWidgetWrapper::Number(w) => w.raw_value(),
            PromptWidgetWrapper::Date(w) => w.raw_value(),
            PromptWidgetWrapper::Time(w) => w.raw_value(),
            PromptWidgetWrapper::DateTime(w) => w.raw_value(),
            PromptWidgetWrapper::PredefinedValues(w) => w.raw_value(),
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
