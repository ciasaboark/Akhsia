use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::fields::{DefaultDate, DefaultTime, FormatField, authors_language, section};
use crate::state::{PromptDataType, PromptDateTimeConfig};

/// Owns the date-time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DateTimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    date: DefaultDate,
    time: DefaultTime,
    format: FormatField,
}

impl DateTimePromptConfigWidgets {
    /// Builds a blank date-time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateTimeConfig { language: authors_language(), ..PromptDateTimeConfig::default() })
    }

    /// Builds the date-time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateTimeConfig) -> Self {
        let format = FormatField::new("Date-Time Format", &config.date_time_format, config.language.as_deref());
        let date_format = {
            let format = format.clone();
            Rc::new(move || Some(format_config(&format).format().ok()?.date_and_time().0))
        };
        let time_format = {
            let format = format.clone();
            Rc::new(move || Some(format_config(&format).format().ok()?.date_and_time().1))
        };
        let date = DefaultDate::new("Default Date", config.date_default_kind, config.default_date.as_deref(), date_format);
        let time = DefaultTime::new("Default Time", config.time_default_kind, config.default_time.as_deref(), time_format);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 14);
        root.append(&section("Date Portion", date.root()));
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&section("Time Portion", time.root()));
        root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
        root.append(&format.root);

        let widgets = Self { root, date, time, format };
        widgets.show_format();
        widgets.format.connect_changed({
            let widgets = widgets.clone();
            move || widgets.show_format()
        });
        widgets
    }

    /// Reads the current date-time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateTimeConfig {
        PromptDateTimeConfig {
            date_default_kind: self.date.kind(),
            default_date: self.date.value(),
            time_default_kind: self.time.kind(),
            default_time: self.time.value(),
            ..format_config(&self.format)
        }
    }

    /// Returns the first validation error for the date-time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::DateTime(self.config()))
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.date.connect_changed(on_changed.clone());
        self.time.connect_changed(on_changed.clone());
        self.format.connect_changed(on_changed);
    }

    /// Shows an example of the format, and whether the pickers can be used with it.
    fn show_format(&self) {
        let format = self.config().format().ok();
        self.format.show_example(format.as_ref());
        self.date.set_has_format(format.is_some());
        self.time.set_has_format(format.is_some());
    }
}

/// The settings of the format alone.
fn format_config(format: &FormatField) -> PromptDateTimeConfig {
    PromptDateTimeConfig { date_time_format: format.text(), language: format.language(), ..PromptDateTimeConfig::default() }
}
