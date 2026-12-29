use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::fields::{DefaultTime, FormatField, authors_language};
use crate::state::{PromptDataType, PromptTimeConfig};

/// Owns the time-specific prompt configuration controls.
#[derive(Clone)]
pub(crate) struct TimePromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    default: DefaultTime,
    format: FormatField,
}

impl TimePromptConfigWidgets {
    /// Builds a blank time prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptTimeConfig { language: authors_language(), ..PromptTimeConfig::default() })
    }

    /// Builds the time prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptTimeConfig) -> Self {
        let format = FormatField::new("Time Format", &config.time_format, config.language.as_deref());
        let source = {
            let format = format.clone();
            Rc::new(move || time_config(&format).format().ok())
        };
        let default = DefaultTime::new("Default Value", config.default_kind, config.default_value.as_deref(), source);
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

    /// Reads the current time configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptTimeConfig {
        PromptTimeConfig { default_kind: self.default.kind(), default_value: self.default.value(), ..time_config(&self.format) }
    }

    /// Returns the first validation error for the time-specific controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        super::first_issue(PromptDataType::Time(self.config()))
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.default.connect_changed(on_changed.clone());
        self.format.connect_changed(on_changed);
    }

    /// Shows an example of the format, and whether the time picker can be used with it.
    fn show_format(&self) {
        let format = self.config().format().ok();
        self.format.show_example(format.as_ref());
        self.default.set_has_format(format.is_some());
    }
}

/// The settings of the format alone.
fn time_config(format: &FormatField) -> PromptTimeConfig {
    PromptTimeConfig { time_format: format.text(), language: format.language(), ..PromptTimeConfig::default() }
}
