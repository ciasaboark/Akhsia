use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::PromptPredefinedValuesConfig;

/// Owns the predefined-values prompt configuration controls.
#[derive(Clone)]
pub(crate) struct PredefinedValuesPromptConfigWidgets {
    /// Root widget inserted into the prompt editor's type-specific slot.
    pub(crate) root: gtk::Box,
    values_buffer: gtk::TextBuffer,
}

impl PredefinedValuesPromptConfigWidgets {
    /// Builds a blank predefined-values prompt settings panel.
    pub(crate) fn new() -> Self {
        Self::from_config(&PromptPredefinedValuesConfig::default())
    }

    /// Builds the predefined-values prompt settings panel from an existing configuration.
    pub(crate) fn from_config(config: &PromptPredefinedValuesConfig) -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
        root.set_hexpand(true);

        let values_buffer = gtk::TextBuffer::new(None);
        values_buffer.set_text(&config.values.join("\n"));

        let values_view = gtk::TextView::with_buffer(&values_buffer);
        values_view.set_monospace(true);
        values_view.set_wrap_mode(gtk::WrapMode::None);
        values_view.set_vexpand(true);
        values_view.set_hexpand(true);

        let scroller = gtk::ScrolledWindow::new();
        scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
        scroller.set_min_content_height(140);
        scroller.set_child(Some(&values_view));
        root.append(&build_labeled_field("Values", &scroller));

        let hint = gtk::Label::new(Some(
            "Enter one value per line. Blank lines are ignored. The first value is the default.",
        ));
        hint.set_xalign(0.0);
        hint.add_css_class("dim-label");
        hint.set_wrap(true);
        root.append(&hint);

        Self {
            root,
            values_buffer,
        }
    }

    /// Reads the current predefined-values configuration from the GTK controls.
    pub(crate) fn config(&self) -> PromptPredefinedValuesConfig {
        PromptPredefinedValuesConfig {
            values: clean_predefined_values(&self.raw_values_text()),
        }
    }

    /// Returns the first validation error for the predefined-values controls.
    pub(crate) fn validation_error(&self) -> Option<String> {
        let values = clean_predefined_values(&self.raw_values_text());
        values
            .is_empty()
            .then(|| String::from("At least one predefined value is required."))
    }

    /// Registers validation callbacks for controls that can change validity.
    pub(crate) fn connect_validation_changed(&self, on_changed: impl Fn() + Clone + 'static) {
        self.values_buffer.connect_changed(move |_| on_changed());
    }

    /// Returns the raw text from the values editor.
    fn raw_values_text(&self) -> String {
        self.values_buffer
            .text(
                &self.values_buffer.start_iter(),
                &self.values_buffer.end_iter(),
                false,
            )
            .to_string()
    }
}

/// Builds a vertical label/input pair for predefined-values-specific options.
fn build_labeled_field(label: &str, widget: &impl IsA<gtk::Widget>) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    row.append(&label);
    row.append(widget);
    row
}

/// Converts multiline text into stored predefined values, dropping only blank lines.
pub(crate) fn clean_predefined_values(raw_values: &str) -> Vec<String> {
    raw_values
        .lines()
        .filter(|line| !line.trim().is_empty())
        .map(ToString::to_string)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::clean_predefined_values;

    /// Verifies that blank lines are removed without altering meaningful value text.
    #[test]
    fn predefined_value_cleaning_drops_blank_lines_but_preserves_value_whitespace() {
        /*
         * Users may intentionally include leading or trailing spaces in a
         * picklist value, so only lines that are entirely whitespace should be
         * removed before validation and storage.
         */
        let cleaned = clean_predefined_values("alpha\n  beta  \n   \n\n\t\n gamma");
        assert_eq!(
            cleaned,
            vec![
                String::from("alpha"),
                String::from("  beta  "),
                String::from(" gamma"),
            ]
        );
    }

    /// Verifies that whitespace-only input does not produce a valid picklist.
    #[test]
    fn predefined_value_cleaning_returns_empty_for_whitespace_only_input() {
        /*
         * The prompt editor requires at least one selectable value.  A text
         * area full of visual whitespace should fail that validation.
         */
        assert!(clean_predefined_values(" \n\t\n\n").is_empty());
    }
}
