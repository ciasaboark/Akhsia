use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::{PromptDataType, PromptTimeConfig};
use crate::ui::date_picker;

/// Owns the time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct TimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_value_entry: gtk::Entry,
    time_button: gtk::Button,
    time_format_entry: gtk::Entry,
}

impl TimePromptConfigWidgets {
    /// Builds a blank time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptTimeConfig::default())
    }

    /// Builds the time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptTimeConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let value_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        value_row.set_hexpand(true);
        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_placeholder_text(Some("Optional default time"));
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
        time_button.set_tooltip_text(Some("Select default time"));
        value_row.append(&default_value_entry);
        value_row.append(&time_button);
        root.append(&build_labeled_field("Default Value", &value_row));

        let time_format_entry = gtk::Entry::new();
        time_format_entry.set_hexpand(true);
        time_format_entry.set_text(&config.time_format);
        root.append(&build_labeled_field("Time Format", &time_format_entry));

        let widgets = Self {
            root,
            default_value_entry,
            time_button,
            time_format_entry,
        };
        widgets.install_time_popover();
        widgets.update_time_button_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptTimeConfig {
        PromptTimeConfig {
            default_value: optional_trimmed_text(&self.default_value_entry.text()),
            time_format: self.time_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::Time(self.config()))
    }

    /// The format, when it can be used.
    fn format(&self) -> Option<PromptFormat> {
        PromptFormat::new(PromptFormatKind::Time, &self.time_format_entry.text()).ok()
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_default_changed = on_changed.clone();
        self.default_value_entry
            .connect_changed(move |_| on_default_changed());
        self.time_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for selector availability.
    fn connect_internal_state_updates(&self) {
        let widgets = self.clone();
        self.time_format_entry.connect_changed(move |_| {
            widgets.update_time_button_state();
        });
    }

    /// Disables the selector button when the format cannot be used for output.
    fn update_time_button_state(&self) {
        self.time_button.set_sensitive(self.format().is_some());
    }

    /// Opens the time picker beside the default value.
    fn install_time_popover(&self) {
        let (opening, widgets) = (self.clone(), self.clone());
        date_picker::connect_time_picker(
            &self.time_button,
            move || {
                let format = opening.format()?;
                let time = format.read(&opening.default_value_entry.text()).ok().map(|(time, _)| time);
                Some((format, time))
            },
            move |time| {
                if let Some(format) = widgets.format() {
                    widgets.default_value_entry.set_text(&format.write(&time));
                }
            },
        );
    }
}

/// Builds a vertical label/input pair for time-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Converts empty strings into absent optional values.
fn optional_trimmed_text(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}
