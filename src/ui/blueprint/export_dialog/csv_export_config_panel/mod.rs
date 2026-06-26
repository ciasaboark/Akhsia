//! Reusable Blueprint-backed CSV export configuration panel.
//!
//! This widget owns the CSV-specific export controls that appear inside the
//! export dialog shell. The shell listens for the panel's suffix notifications
//! so it can keep the filename extension aligned with the active delimiter.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::export::csv::{parse_csv_delimiter, CsvExportOptions, CsvQuoteStyle};

/// Validation error returned when the CSV panel cannot be converted into export options.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CsvPanelError {
    /// The custom delimiter field was empty when the custom delimiter option was selected.
    EmptyCustomDelimiter,
    /// The custom delimiter was not a valid single-byte character.
    InvalidCustomDelimiter(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CsvDelimiterChoice {
    Comma,
    Tab,
    Pipe,
    Custom,
}

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the CSV configuration layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp")]
    pub struct AkhCsvExportConfigPanelContent {
        #[template_child]
        pub delimiter_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub custom_delimiter_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub custom_delimiter_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub header_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub quote_style_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub encoding_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub bom_switch: TemplateChild<gtk::Switch>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhCsvExportConfigPanelContent {
        const NAME: &'static str = "AkhCsvExportConfigPanelContent";
        type Type = super::AkhCsvExportConfigPanelContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhCsvExportConfigPanelContent {}
    impl WidgetImpl for AkhCsvExportConfigPanelContent {}
    impl BoxImpl for AkhCsvExportConfigPanelContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for CSV export configuration.
    pub struct AkhCsvExportConfigPanelContent(ObjectSubclass<imp::AkhCsvExportConfigPanelContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhCsvExportConfigPanelContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable CSV export configuration panel wrapper.
#[derive(Clone)]
pub(crate) struct AkhCsvExportConfigPanel {
    content: AkhCsvExportConfigPanelContent,
    suffix_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
}

impl AkhCsvExportConfigPanel {
    /// Constructs a new CSV export configuration panel with the default state.
    pub(crate) fn new() -> Self {
        let content = AkhCsvExportConfigPanelContent::new();
        content.imp().delimiter_dropdown.set_selected(0);
        content.imp().custom_delimiter_box.set_visible(false);
        content.imp().header_switch.set_active(true);
        content.imp().quote_style_dropdown.set_selected(0);
        content.imp().encoding_dropdown.set_selected(0);
        content.imp().bom_switch.set_active(false);

        let panel = Self {
            content,
            suffix_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        panel.install_internal_handlers();
        panel
    }

    /// Returns a reference to the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Connects a listener for filename suffix changes.
    ///
    /// The listener is invoked immediately with the current suffix and then
    /// again whenever the delimiter selection or custom delimiter text changes.
    pub(crate) fn connect_suffix_changed<F: Fn(String) + 'static>(&self, callback: F) {
        self.suffix_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_suffix_changed();
    }

    /// Emits the currently selected suffix to every registered listener.
    pub(crate) fn emit_suffix_changed(&self) {
        let suffix = self.preferred_suffix();
        for callback in self.suffix_changed_callbacks.borrow().iter() {
            callback(suffix.clone());
        }
    }

    /// Returns the current CSV options from the panel controls.
    ///
    /// Returns an error if the custom delimiter option is selected but the
    /// custom delimiter entry is empty or invalid.
    pub(crate) fn options(&self) -> Result<CsvExportOptions, CsvPanelError> {
        let delimiter = self.selected_delimiter()?;
        let include_headers = self.content.imp().header_switch.is_active();
        let quote_style = self.selected_quote_style();

        Ok(CsvExportOptions {
            delimiter,
            include_headers,
            quote_style,
        })
    }

    /// Applies the given CSV options to the panel controls.
    pub(crate) fn set_options(&self, options: &CsvExportOptions) {
        self.set_delimiter(options.delimiter);
        self.content
            .imp()
            .header_switch
            .set_active(options.include_headers);
        self.set_quote_style(options.quote_style);
    }

    /// Returns the preferred filename suffix for the currently selected delimiter.
    ///
    /// - Comma -> `.csv`
    /// - Tab -> `.tsv`
    /// - Pipe -> `.psv`
    /// - Custom -> `.csv`
    pub(crate) fn preferred_suffix(&self) -> String {
        match self.active_delimiter_choice() {
            CsvDelimiterChoice::Comma => ".csv",
            CsvDelimiterChoice::Tab => ".tsv",
            CsvDelimiterChoice::Pipe => ".psv",
            CsvDelimiterChoice::Custom => ".csv",
        }
        .to_string()
    }

    /// Returns the active delimiter choice.
    fn active_delimiter_choice(&self) -> CsvDelimiterChoice {
        match self.content.imp().delimiter_dropdown.selected() {
            0 => CsvDelimiterChoice::Comma,
            1 => CsvDelimiterChoice::Tab,
            2 => CsvDelimiterChoice::Pipe,
            _ => CsvDelimiterChoice::Custom,
        }
    }

    /// Resolves the active delimiter byte and validates the custom delimiter entry.
    fn selected_delimiter(&self) -> Result<u8, CsvPanelError> {
        match self.active_delimiter_choice() {
            CsvDelimiterChoice::Comma => Ok(b','),
            CsvDelimiterChoice::Tab => Ok(b'\t'),
            CsvDelimiterChoice::Pipe => Ok(b'|'),
            CsvDelimiterChoice::Custom => {
                let text = self.content.imp().custom_delimiter_entry.text();
                if text.is_empty() {
                    return Err(CsvPanelError::EmptyCustomDelimiter);
                }

                parse_csv_delimiter(text.as_str())
                    .map_err(CsvPanelError::InvalidCustomDelimiter)
            }
        }
    }

    /// Reads the quote style from the quote-style dropdown.
    fn selected_quote_style(&self) -> CsvQuoteStyle {
        match self.content.imp().quote_style_dropdown.selected() {
            1 => CsvQuoteStyle::Always,
            2 => CsvQuoteStyle::NonNumeric,
            3 => CsvQuoteStyle::Never,
            _ => CsvQuoteStyle::Necessary,
        }
    }

    /// Sets the active delimiter dropdown item based on a byte value.
    fn set_delimiter(&self, delimiter: u8) {
        let imp = self.content.imp();
        match delimiter {
            b',' => imp.delimiter_dropdown.set_selected(0),
            b'\t' => imp.delimiter_dropdown.set_selected(1),
            b'|' => imp.delimiter_dropdown.set_selected(2),
            _ => {
                imp.delimiter_dropdown.set_selected(3);
                imp.custom_delimiter_entry
                    .set_text(std::str::from_utf8(&[delimiter]).unwrap_or(""));
            }
        }
        self.sync_custom_delimiter_visibility();
    }

    /// Sets the quote-style dropdown to match the requested value.
    fn set_quote_style(&self, style: CsvQuoteStyle) {
        let selected = match style {
            CsvQuoteStyle::Necessary => 0,
            CsvQuoteStyle::Always => 1,
            CsvQuoteStyle::NonNumeric => 2,
            CsvQuoteStyle::Never => 3,
        };
        self.content.imp().quote_style_dropdown.set_selected(selected);
    }

    /// Keeps the custom-delimiter row in sync with the delimiter dropdown.
    fn sync_custom_delimiter_visibility(&self) {
        self.content
            .imp()
            .custom_delimiter_box
            .set_visible(matches!(
                self.active_delimiter_choice(),
                CsvDelimiterChoice::Custom
            ));
    }

    /// Installs internal listeners that keep the Blueprint layout responsive.
    fn install_internal_handlers(&self) {
        let panel = self.clone();
        self.content
            .imp()
            .delimiter_dropdown
            .connect_selected_notify(move |_| {
                panel.sync_custom_delimiter_visibility();
                panel.emit_suffix_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .custom_delimiter_entry
            .connect_changed(move |_| {
                panel.emit_suffix_changed();
            });
    }
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Verifies the panel defaults to comma delimiter, headers enabled, and Necessary quote style.
    #[gtk::test]
    fn csv_export_config_panel_defaults_to_comma_headers_and_necessary_quote_style() {
        let panel = AkhCsvExportConfigPanel::new();
        let options = panel
            .options()
            .expect("The default CSV panel state should produce valid CSV options.");

        assert_eq!(
            options.delimiter,
            b',',
            "The default delimiter should be comma."
        );
        assert!(
            options.include_headers,
            "Headers should be enabled by default."
        );
        assert_eq!(
            options.quote_style,
            CsvQuoteStyle::Necessary,
            "The quote style should default to Necessary."
        );
    }

    /// Verifies the panel reports `.tsv` and `.psv` for tab and pipe delimiters.
    #[gtk::test]
    fn csv_export_config_panel_returns_tsv_and_psv_suffixes_for_tab_and_pipe_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        panel.content.imp().delimiter_dropdown.set_selected(1);
        assert_eq!(
            panel.preferred_suffix(),
            ".tsv",
            "Tab should map to .tsv."
        );

        panel.content.imp().delimiter_dropdown.set_selected(2);
        assert_eq!(
            panel.preferred_suffix(),
            ".psv",
            "Pipe should map to .psv."
        );
    }

    /// Verifies comma and custom delimiters both report `.csv` as the preferred suffix.
    #[gtk::test]
    fn csv_export_config_panel_returns_csv_suffix_for_comma_and_custom_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Comma should map to .csv."
        );

        panel.content.imp().delimiter_dropdown.set_selected(3);
        panel.content.imp().custom_delimiter_entry.set_text(";");
        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Custom delimiters should still map to .csv."
        );
    }

    /// Verifies the panel emits the current suffix immediately and after the delimiter changes.
    #[gtk::test]
    fn csv_export_config_panel_emits_suffix_changes() {
        let panel = AkhCsvExportConfigPanel::new();
        let suffixes = Rc::new(RefCell::new(Vec::<String>::new()));

        let suffixes_for_callback = suffixes.clone();
        panel.connect_suffix_changed(move |suffix| {
            suffixes_for_callback.borrow_mut().push(suffix);
        });

        assert_eq!(
            suffixes.borrow().as_slice(),
            &[".csv".to_string()],
            "Connecting the listener should immediately emit the current suffix."
        );

        panel.content.imp().delimiter_dropdown.set_selected(1);
        assert_eq!(
            suffixes.borrow().last().map(String::as_str),
            Some(".tsv"),
            "Switching to Tab should emit the new suffix."
        );

        panel.content.imp().delimiter_dropdown.set_selected(3);
        panel.content.imp().custom_delimiter_entry.set_text(";");
        assert_eq!(
            suffixes.borrow().last().map(String::as_str),
            Some(".csv"),
            "Custom delimiters should still emit .csv."
        );
    }

    /// Verifies that selecting custom delimiters without a value returns a validation error.
    #[gtk::test]
    fn csv_export_config_panel_rejects_empty_custom_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();
        panel.content.imp().delimiter_dropdown.set_selected(3);
        panel.content.imp().custom_delimiter_entry.set_text("");

        let result = panel.options();
        assert!(
            result.is_err(),
            "Reading options with an empty custom delimiter should fail."
        );
        assert_eq!(
            result.unwrap_err(),
            CsvPanelError::EmptyCustomDelimiter,
            "The panel should reject empty custom delimiters."
        );
    }
}
