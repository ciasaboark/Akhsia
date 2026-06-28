//! Blueprint-backed prompt dialog widgets.
//!
//! This module will host the reusable runtime prompt shell and the
//! type-specific prompt input widgets that the shell inserts on the fly.

pub(crate) mod prompt_dialog_shell;
pub(crate) mod string_prompt_input;
pub(crate) mod number_prompt_input;
pub(crate) mod date_prompt_input;
pub(crate) mod time_prompt_input;
pub(crate) mod date_time_prompt_input;
pub(crate) mod predefined_values_prompt_input;

pub(crate) use prompt_dialog_shell::AkhPromptDialogShell;

/// Trait for prompt widgets that can report validity and content changes.
pub(crate) trait PromptWidgetValidity {
    /// Returns whether the widget's current value is valid.
    fn is_valid(&self) -> bool;

    /// Connects a callback for validity changes.
    fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F);

    /// Connects a callback for content changes.
    fn connect_content_changed<F: Fn() + 'static>(&self, callback: F);
}
