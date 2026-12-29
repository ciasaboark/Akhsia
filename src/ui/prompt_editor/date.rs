use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::{PromptDataType, PromptDateConfig, PromptDateDefaultKind};
use crate::ui::date_picker;

/// Owns the date-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DatePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default_kind_selector: gtk::ComboBoxText,
    typed_value_row: gtk::Box,
    default_value_entry: gtk::Entry,
    calendar_button: gtk::Button,
    date_format_entry: gtk::Entry,
}

impl DatePromptConfigWidgets {
    /// Builds a blank date prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateConfig::default())
    }

    /// Builds the date prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let default_kind_selector = gtk::ComboBoxText::new();
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::TypeIn);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Today);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Tomorrow);
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::Yesterday);
        append_default_kind(
            &default_kind_selector,
            PromptDateDefaultKind::BeginningOfWeek,
        );
        append_default_kind(&default_kind_selector, PromptDateDefaultKind::EndOfWeek);
        default_kind_selector.set_active_id(Some(config.default_kind.id()));
        root.append(&build_labeled_field(
            "Default Date Type",
            &default_kind_selector,
        ));

        let typed_value_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        typed_value_row.set_hexpand(true);
        let default_value_entry = gtk::Entry::new();
        default_value_entry.set_hexpand(true);
        default_value_entry.set_placeholder_text(Some("Optional default date"));
        default_value_entry.set_text(config.default_value.as_deref().unwrap_or_default());
        let calendar_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
        calendar_button.set_tooltip_text(Some("Select default date"));
        typed_value_row.append(&default_value_entry);
        typed_value_row.append(&calendar_button);
        root.append(&build_labeled_field("Default Value", &typed_value_row));

        let date_format_entry = gtk::Entry::new();
        date_format_entry.set_hexpand(true);
        date_format_entry.set_text(&config.date_format);
        root.append(&build_labeled_field("Date Format", &date_format_entry));

        let widgets = Self {
            root,
            default_kind_selector,
            typed_value_row,
            default_value_entry,
            calendar_button,
            date_format_entry,
        };
        widgets.install_calendar_popover();
        widgets.update_visibility_and_calendar_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current date configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateConfig {
        let default_kind = self.default_kind();
        PromptDateConfig {
            default_kind: default_kind.clone(),
            default_value: default_kind
                .uses_typed_value()
                .then(|| optional_trimmed_text(&self.default_value_entry.text()))
                .flatten(),
            date_format: self.date_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the date-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::Date(self.config()))
    }

    /// The format, when it can be used.
    fn format(&self) -> Option<PromptFormat> {
        PromptFormat::new(PromptFormatKind::Date, &self.date_format_entry.text()).ok()
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_kind_changed = on_changed.clone();
        self.default_kind_selector
            .connect_changed(move |_| on_kind_changed());
        let on_default_changed = on_changed.clone();
        self.default_value_entry
            .connect_changed(move |_| on_default_changed());
        self.date_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for visibility and calendar availability.
    fn connect_internal_state_updates(&self) {
        {
            let widgets = self.clone();
            self.default_kind_selector.connect_changed(move |_| {
                widgets.update_visibility_and_calendar_state();
            });
        }
        {
            let widgets = self.clone();
            self.date_format_entry.connect_changed(move |_| {
                widgets.update_visibility_and_calendar_state();
            });
        }
    }

    /// Updates typed-date visibility and disables the calendar when the format is invalid.
    fn update_visibility_and_calendar_state(&self) {
        let uses_typed_value = self.default_kind().uses_typed_value();
        self.typed_value_row.set_visible(uses_typed_value);
        self.calendar_button
            .set_sensitive(uses_typed_value && self.format().is_some());
    }

    /// Returns the selected default date kind.
    fn default_kind(&self) -> PromptDateDefaultKind {
        self.default_kind_selector
            .active_id()
            .as_deref()
            .map(PromptDateDefaultKind::from_id)
            .unwrap_or_default()
    }

    /// Installs a small GTK calendar popover on the date selector button.
    fn install_calendar_popover(&self) {
        let calendar = gtk::Calendar::new();
        let popover = gtk::Popover::builder().child(&calendar).build();
        popover.set_parent(&self.calendar_button);
        self.calendar_button.connect_clicked({
            let (widgets, calendar, popover) = (self.clone(), calendar.clone(), popover.clone());
            move |_| {
                let date = widgets.format().and_then(|format| format.read(&widgets.default_value_entry.text()).ok());
                date_picker::show_date(&calendar, date.as_ref().map(|(date, _)| date));
                popover.popup();
            }
        });
        let widgets = self.clone();
        date_picker::connect_day_chosen(&calendar, move |calendar| {
            popover.popdown();
            if let Some(format) = widgets.format() {
                widgets.default_value_entry.set_text(&format.write(&date_picker::shown_date(calendar)));
            }
        });
    }
}

/// Adds one date default kind to the default type selector.
fn append_default_kind(selector: &gtk::ComboBoxText, kind: PromptDateDefaultKind) {
    selector.append(Some(kind.id()), kind.label());
}

/// Builds a vertical label/input pair for date-specific options.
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
