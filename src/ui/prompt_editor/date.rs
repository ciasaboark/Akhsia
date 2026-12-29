use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::fields::{DefaultDate, FormatField, authors_language};
use crate::state::{PromptDataType, PromptDateConfig};

/// Owns the date-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct DatePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default: DefaultDate,
    format: FormatField,
}

impl DatePromptConfigWidgets {
    /// Builds a blank date prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptDateConfig { language: authors_language(), ..PromptDateConfig::default() })
    }

    /// Builds the date prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptDateConfig) -> Self {
        let format = FormatField::new("Date Format", &config.date_format, config.language.as_deref());
        let source = {
            let format = format.clone();
            Rc::new(move || date_config(&format).format().ok())
        };
        let default = DefaultDate::new("Default Value", config.default_kind, config.default_value.as_deref(), source);
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
        root.append(default.root());
        root.append(&format.root);

        let widgets = Self { root, default, format };
        widgets.show_format();
        widgets.format.connect_changed({
            let widgets = widgets.clone();
            move || widgets.show_format()
        });
        widgets
    }

    /// Reads the current date configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptDateConfig {
        PromptDateConfig { default_kind: self.default.kind(), default_value: self.default.value(), ..date_config(&self.format) }
    }

    /// Returns the first validation error for the date-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::Date(self.config()))
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.default.connect_changed(on_changed.clone());
        self.format.connect_changed(on_changed);
    }

    /// Shows an example of the format, and whether the calendar can be used with it.
    fn show_format(&self) {
        let format = self.config().format().ok();
        self.format.show_example(format.as_ref());
        self.default.set_has_format(format.is_some());
    }
}

/// The settings of the format alone.
fn date_config(format: &FormatField) -> PromptDateConfig {
    PromptDateConfig { date_format: format.text(), language: format.language(), ..PromptDateConfig::default() }
}
