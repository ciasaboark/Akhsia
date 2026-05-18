use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::PromptNumberConfig;

/// Owns the number-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct NumberPromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_value_entry: gtk::Entry,
    enforce_min_check: gtk::CheckButton,
    min_value_entry: gtk::Entry,
    enforce_max_check: gtk::CheckButton,
    max_value_entry: gtk::Entry,
}

impl NumberPromptConfigWidgets {
    /// Builds a blank number prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptNumberConfig::default())
    }

    /// Builds the number prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptNumberConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        root.append(&build_labeled_field("Default Value", &default_value_entry));

        let bounds_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let enforce_min_check = gtk::CheckButton::with_label("Enforce Min Value");
        let min_value_entry = build_number_entry();
        if let Some(min_value) = config.min_value.as_deref() {
            enforce_min_check.set_active(true);
            min_value_entry.set_text(min_value);
        }
        min_value_entry.set_sensitive(enforce_min_check.is_active());
        bounds_row.append(&build_bound_group(&enforce_min_check, &min_value_entry));

        let enforce_max_check = gtk::CheckButton::with_label("Enforce Max Value");
        let max_value_entry = build_number_entry();
        if let Some(max_value) = config.max_value.as_deref() {
            enforce_max_check.set_active(true);
            max_value_entry.set_text(max_value);
        }
        max_value_entry.set_sensitive(enforce_max_check.is_active());
        bounds_row.append(&build_bound_group(&enforce_max_check, &max_value_entry));
        root.append(&bounds_row);

        {
            let min_value_entry = min_value_entry.clone();
            enforce_min_check.connect_toggled(move |check| {
                /*
                 * Keep the value visible while disabled so users can toggle
                 * the rule back on without losing the previously typed bound.
                 */
                min_value_entry.set_sensitive(check.is_active());
            });
        }
        {
            let max_value_entry = max_value_entry.clone();
            enforce_max_check.connect_toggled(move |check| {
                max_value_entry.set_sensitive(check.is_active());
            });
        }

        Self {
            root,
            default_value_entry,
            enforce_min_check,
            min_value_entry,
            enforce_max_check,
            max_value_entry,
        }
    }

    /// Reads the current number configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptNumberConfig {
        PromptNumberConfig {
            default_value: optional_trimmed_text(&self.default_value_entry.text()),
            min_value: self
                .enforce_min_check
                .is_active()
                .then(|| self.min_value_entry.text())
                .and_then(|value| optional_trimmed_text(&value)),
            max_value: self
                .enforce_max_check
                .is_active()
                .then(|| self.max_value_entry.text())
                .and_then(|value| optional_trimmed_text(&value)),
        }
    }

    /// Returns the first validation error for the number-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        let default_value = optional_trimmed_text(&self.default_value_entry.text());
        let min_value = self
            .enforce_min_check
            .is_active()
            .then(|| self.min_value_entry.text())
            .and_then(|value| optional_trimmed_text(&value));
        let max_value = self
            .enforce_max_check
            .is_active()
            .then(|| self.max_value_entry.text())
            .and_then(|value| optional_trimmed_text(&value));

        let default_value = match parse_optional_number(default_value.as_deref(), "Default value") {
            Ok(value) => value,
            Err(error) => return Some(error),
        };
        let min_value = match parse_optional_number(min_value.as_deref(), "Minimum value") {
            Ok(value) => value,
            Err(error) => return Some(error),
        };
        let max_value = match parse_optional_number(max_value.as_deref(), "Maximum value") {
            Ok(value) => value,
            Err(error) => return Some(error),
        };

        if self.enforce_min_check.is_active() && min_value.is_none() {
            return Some(String::from("Minimum value is required when enabled."));
        }
        if self.enforce_max_check.is_active() && max_value.is_none() {
            return Some(String::from("Maximum value is required when enabled."));
        }
        if let (Some(min_value), Some(max_value)) = (min_value, max_value)
            && min_value > max_value
        {
            return Some(String::from(
                "Minimum value must be less than or equal to maximum value.",
            ));
        }
        if let (Some(default_value), Some(min_value)) = (default_value, min_value)
            && default_value < min_value
        {
            return Some(String::from(
                "Default value must be greater than or equal to minimum value.",
            ));
        }
        if let (Some(default_value), Some(max_value)) = (default_value, max_value)
            && default_value > max_value
        {
            return Some(String::from(
                "Default value must be less than or equal to maximum value.",
            ));
        }

        None
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_default = on_changed.clone();
        self.default_value_entry
            .connect_changed(move |_| on_default());
        let on_min_toggled = on_changed.clone();
        self.enforce_min_check
            .connect_toggled(move |_| on_min_toggled());
        let on_min_value = on_changed.clone();
        self.min_value_entry
            .connect_changed(move |_| on_min_value());
        let on_max_toggled = on_changed.clone();
        self.enforce_max_check
            .connect_toggled(move |_| on_max_toggled());
        self.max_value_entry.connect_changed(move |_| on_changed());
    }
}

/// Builds a vertical label/input pair for number-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Builds one numeric-bound group with its toggle above the numeric input.
fn build_bound_group(check: &gtk::CheckButton, entry: &gtk::Entry) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.set_hexpand(true);
    check.set_halign(gtk::Align::Start);
    row.append(check);
    row.append(entry);
    row
}

/// Builds a text entry used for numeric values.
fn build_number_entry() -> gtk::Entry {
    let entry = gtk::Entry::new();
    entry.set_hexpand(true);
    entry.set_input_purpose(gtk::InputPurpose::Number);
    entry
}

/// Parses an optional user-entered number and formats errors with field context.
fn parse_optional_number(value: Option<&str>, label: &str) -> Result<Option<f64>, String> {
    match value {
        Some(value) => match value.parse::<f64>() {
            Ok(parsed) if parsed.is_finite() => Ok(Some(parsed)),
            _ => Err(format!("{label} must be a valid number.")),
        },
        None => Ok(None),
    }
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
