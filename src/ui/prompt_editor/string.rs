use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::PromptStringConfig;

/// Owns the string-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct StringPromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_value_entry: gtk::Entry,
    enforce_min_check: gtk::CheckButton,
    min_length_spin: gtk::SpinButton,
    enforce_max_check: gtk::CheckButton,
    max_length_spin: gtk::SpinButton,
}

impl StringPromptConfigWidgets {
    /// Builds a blank string prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptStringConfig::default())
    }

    /// Builds the string prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptStringConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        root.append(&build_labeled_field("Default Value", &default_value_entry));

        let length_row = gtk::Box::new(gtk::Orientation::Horizontal, 12);
        let enforce_min_check = gtk::CheckButton::with_label("Enforce Min Length");
        let min_length_spin = build_length_spin();
        if let Some(min_length) = config.min_length {
            enforce_min_check.set_active(true);
            min_length_spin.set_value(min_length as f64);
        }
        min_length_spin.set_sensitive(enforce_min_check.is_active());
        length_row.append(&build_length_rule_group(
            &enforce_min_check,
            &min_length_spin,
        ));

        let enforce_max_check = gtk::CheckButton::with_label("Enforce Max Length");
        let max_length_spin = build_length_spin();
        if let Some(max_length) = config.max_length {
            enforce_max_check.set_active(true);
            max_length_spin.set_value(max_length as f64);
        }
        max_length_spin.set_sensitive(enforce_max_check.is_active());
        length_row.append(&build_length_rule_group(
            &enforce_max_check,
            &max_length_spin,
        ));
        root.append(&length_row);

        {
            let min_length_spin = min_length_spin.clone();
            enforce_min_check.connect_toggled(move |check| {
                /*
                 * The disabled spinner remains visible so the layout does not
                 * jump when users toggle the validation rule.
                 */
                min_length_spin.set_sensitive(check.is_active());
            });
        }
        {
            let max_length_spin = max_length_spin.clone();
            enforce_max_check.connect_toggled(move |check| {
                max_length_spin.set_sensitive(check.is_active());
            });
        }

        Self {
            root,
            default_value_entry,
            enforce_min_check,
            min_length_spin,
            enforce_max_check,
            max_length_spin,
        }
    }

    /// Reads the current string configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptStringConfig {
        PromptStringConfig {
            default_value: optional_trimmed_text(&self.default_value_entry.text()),
            min_length: self
                .enforce_min_check
                .is_active()
                .then(|| self.min_length_spin.value_as_int().max(0) as u32),
            max_length: self
                .enforce_max_check
                .is_active()
                .then(|| self.max_length_spin.value_as_int().max(0) as u32),
        }
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_min_toggled = on_changed.clone();
        self.enforce_min_check
            .connect_toggled(move |_| on_min_toggled());
        let on_min_value = on_changed.clone();
        self.min_length_spin
            .connect_value_changed(move |_| on_min_value());
        let on_max_toggled = on_changed.clone();
        self.enforce_max_check
            .connect_toggled(move |_| on_max_toggled());
        self.max_length_spin
            .connect_value_changed(move |_| on_changed());
    }
}

/// Builds a vertical label/input pair for string-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Builds one length-rule group with its toggle above the numeric input.
fn build_length_rule_group(check: &gtk::CheckButton, spin: &gtk::SpinButton) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    row.set_hexpand(true);
    check.set_halign(gtk::Align::Start);
    row.append(check);
    row.append(spin);
    row
}

/// Builds the numeric control used for string length bounds.
fn build_length_spin() -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(0.0, 1_000_000.0, 1.0);
    spin.set_digits(0);
    spin.set_width_chars(8);
    spin.set_hexpand(true);
    spin
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
