use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::prompt_format::{PromptFormat, PromptFormatKind};
use crate::state::{PromptDataType, PromptDateDefaultKind, PromptDateTimeConfig};
use crate::ui::date_picker;

/// Owns the date-time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DateTimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    date_default_kind_selector: gtk::ComboBoxText,
    typed_date_row: gtk::Box,
    default_date_entry: gtk::Entry,
    calendar_button: gtk::Button,
    default_time_entry: gtk::Entry,
    time_button: gtk::Button,
    date_time_format_entry: gtk::Entry,
}

impl DateTimePromptConfigWidgets {
    /// Builds a blank date-time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateTimeConfig::default())
    }

    /// Builds the date-time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateTimeConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.set_hexpand(true);

        let date_default_kind_selector = gtk::ComboBoxText::new();
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::TypeIn);
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::Today);
        append_default_kind(&date_default_kind_selector, PromptDateDefaultKind::Tomorrow);
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::Yesterday,
        );
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::BeginningOfWeek,
        );
        append_default_kind(
            &date_default_kind_selector,
            PromptDateDefaultKind::EndOfWeek,
        );
        date_default_kind_selector.set_active_id(Some(config.date_default_kind.id()));
        root.append(&build_labeled_field(
            "Default Date Type",
            &date_default_kind_selector,
        ));

        let typed_date_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        typed_date_row.set_hexpand(true);
        let default_date_entry = gtk::Entry::new();
        default_date_entry.set_hexpand(true);
        default_date_entry.set_placeholder_text(Some("Optional default date"));
        default_date_entry.set_text(config.default_date.as_deref().unwrap_or_default());
        let calendar_button = gtk::Button::from_icon_name("x-office-calendar-symbolic");
        calendar_button.set_tooltip_text(Some("Select default date"));
        typed_date_row.append(&default_date_entry);
        typed_date_row.append(&calendar_button);
        root.append(&build_labeled_field("Default Date", &typed_date_row));

        let time_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
        time_row.set_hexpand(true);
        let default_time_entry = gtk::Entry::new();
        default_time_entry.set_hexpand(true);
        default_time_entry.set_placeholder_text(Some("Optional default time"));
        default_time_entry.set_text(config.default_time.as_deref().unwrap_or_default());
        let time_button = gtk::Button::from_icon_name("preferences-system-time-symbolic");
        time_button.set_tooltip_text(Some("Select default time"));
        time_row.append(&default_time_entry);
        time_row.append(&time_button);
        root.append(&build_labeled_field("Default Time", &time_row));

        let date_time_format_entry = gtk::Entry::new();
        date_time_format_entry.set_hexpand(true);
        date_time_format_entry.set_text(&config.date_time_format);
        root.append(&build_labeled_field(
            "Date-Time Format",
            &date_time_format_entry,
        ));

        let widgets = Self {
            root,
            date_default_kind_selector,
            typed_date_row,
            default_date_entry,
            calendar_button,
            default_time_entry,
            time_button,
            date_time_format_entry,
        };
        widgets.install_calendar_popover();
        widgets.install_time_popover();
        widgets.update_visibility_and_selector_state();
        widgets.connect_internal_state_updates();
        widgets
    }

    /// Reads the current date-time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateTimeConfig {
        let date_default_kind = self.date_default_kind();
        PromptDateTimeConfig {
            date_default_kind: date_default_kind.clone(),
            default_date: date_default_kind
                .uses_typed_value()
                .then(|| optional_trimmed_text(&self.default_date_entry.text()))
                .flatten(),
            default_time: optional_trimmed_text(&self.default_time_entry.text()),
            date_time_format: self.date_time_format_entry.text().trim().to_string(),
        }
    }

    /// Returns the first validation error for the date-time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::DateTime(self.config()))
    }

    /// The formats of the default date and time, when the format can be used.
    fn formats(&self) -> Option<(PromptFormat, PromptFormat)> {
        let format = PromptFormat::new(PromptFormatKind::DateTime, &self.date_time_format_entry.text()).ok()?;
        Some(format.date_and_time())
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        let on_kind_changed = on_changed.clone();
        self.date_default_kind_selector
            .connect_changed(move |_| on_kind_changed());
        let on_date_changed = on_changed.clone();
        self.default_date_entry
            .connect_changed(move |_| on_date_changed());
        let on_time_changed = on_changed.clone();
        self.default_time_entry
            .connect_changed(move |_| on_time_changed());
        self.date_time_format_entry
            .connect_changed(move |_| on_changed());
    }

    /// Installs local UI state updates for smart-date visibility and selector availability.
    fn connect_internal_state_updates(&self) {
        {
            let widgets = self.clone();
            self.date_default_kind_selector.connect_changed(move |_| {
                widgets.update_visibility_and_selector_state();
            });
        }
        {
            let widgets = self.clone();
            self.date_time_format_entry.connect_changed(move |_| {
                widgets.update_visibility_and_selector_state();
            });
        }
    }

    /// Updates typed-date visibility and disables selectors when their format part is invalid.
    fn update_visibility_and_selector_state(&self) {
        let uses_typed_date = self.date_default_kind().uses_typed_value();
        self.typed_date_row.set_visible(uses_typed_date);

        let has_formats = self.formats().is_some();
        self.calendar_button.set_sensitive(uses_typed_date && has_formats);
        self.time_button.set_sensitive(has_formats);
    }

    /// Returns the selected smart date kind.
    fn date_default_kind(&self) -> PromptDateDefaultKind {
        self.date_default_kind_selector
            .active_id()
            .as_deref()
            .map(PromptDateDefaultKind::from_id)
            .unwrap_or_default()
    }

    /// Installs a GTK calendar popover on the date selector button.
    fn install_calendar_popover(&self) {
        let calendar = gtk::Calendar::new();
        let popover = gtk::Popover::builder().child(&calendar).build();
        popover.set_parent(&self.calendar_button);
        self.calendar_button.connect_clicked({
            let (widgets, calendar, popover) = (self.clone(), calendar.clone(), popover.clone());
            move |_| {
                let date = widgets.formats().and_then(|(format, _)| format.read(&widgets.default_date_entry.text()).ok());
                date_picker::show_date(&calendar, date.as_ref().map(|(date, _)| date));
                popover.popup();
            }
        });
        let widgets = self.clone();
        date_picker::connect_day_chosen(&calendar, move |calendar| {
            popover.popdown();
            if let Some((format, _)) = widgets.formats() {
                widgets.default_date_entry.set_text(&format.write(&date_picker::shown_date(calendar)));
            }
        });
    }

    /// Opens the time picker beside the default time.
    fn install_time_popover(&self) {
        let (opening, widgets) = (self.clone(), self.clone());
        date_picker::connect_time_picker(
            &self.time_button,
            move || {
                let (_, format) = opening.formats()?;
                let time = format.read(&opening.default_time_entry.text()).ok().map(|(time, _)| time);
                Some((format, time))
            },
            move |time| {
                if let Some((_, format)) = widgets.formats() {
                    widgets.default_time_entry.set_text(&format.write(&time));
                }
            },
        );
    }
}

/// Adds one date default kind to the smart-date selector.
fn append_default_kind(selector: &gtk::ComboBoxText, kind: PromptDateDefaultKind) {
    selector.append(Some(kind.id()), kind.label());
}

/// Builds a vertical label/input pair for date-time-specific options.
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
