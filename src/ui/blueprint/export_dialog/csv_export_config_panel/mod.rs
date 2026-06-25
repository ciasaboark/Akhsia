//! Reusable Blueprint-backed CSV export configuration panel.
//!
//! Extracted from the imperative CSV controls in `src/export/dialog.rs` so
//! the later export dialog shell can swap it in and out without rebuilding
//! the layout by hand.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::export::csv::{CsvExportOptions, CsvQuoteStyle, parse_csv_delimiter};

/// Validation result when reading CSV options from the panel.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum CsvPanelError {
    /// The custom delimiter field was empty when "Other" was selected.
    EmptyCustomDelimiter,
    /// The custom delimiter was not a valid single-byte character.
    InvalidCustomDelimiter(String),
}

pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the CSV config panel layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp")]
    pub struct AkhCsvExportConfigPanelContent {
        // --- Delimiter controls ---
        #[template_child]
        pub comma_delimiter: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub tab_delimiter: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub pipe_delimiter: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub other_delimiter: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub custom_delimiter_entry: TemplateChild<gtk::Entry>,

        // --- Headers toggle ---
        #[template_child]
        pub headers_check: TemplateChild<gtk::CheckButton>,

        // --- Quote style selector ---
        #[template_child]
        pub quote_combo: TemplateChild<gtk::ComboBoxText>,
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
            // Wire up radio button groups for delimiter selection.
            // Blueprint does not support radio groups natively, so we
            // set the group on each button after template initialization.
            // Use as_ref() in an unsafe block to get the widget reference.
            let widget = unsafe { obj.as_ref() };
            let imp = widget.imp();
            // TemplateChild<T> derefs to T, so we can use &* to get the widget reference.
            // The set_group method requires IsA<Widget>, so we need to pass the widget.
            let comma: &gtk::CheckButton = &imp.comma_delimiter;
            imp.tab_delimiter.set_group(Some(comma));
            imp.pipe_delimiter.set_group(Some(comma));
            imp.other_delimiter.set_group(Some(comma));

            // Populate the quote style combo box imperatively.
            // Blueprint cannot express ComboBoxText items, so we append them here.
            imp.quote_combo.append(Some("necessary"), "Necessary");
            imp.quote_combo.append(Some("always"), "Always");
            imp.quote_combo.append(Some("never"), "Never");
            imp.quote_combo.append(Some("non-numeric"), "Non-numeric");
            imp.quote_combo.set_active_id(Some("necessary"));

            // Set max length on the custom delimiter entry to 1 character.
            imp.custom_delimiter_entry.set_max_length(1);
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

/// The public wrapper that exposes CSV options, suffix, and signal emission.
pub(crate) struct AkhCsvExportConfigPanel {
    content: AkhCsvExportConfigPanelContent,
}

impl AkhCsvExportConfigPanel {
    /// Constructs a new CSV config panel with default values.
    pub(crate) fn new() -> Self {
        let content = AkhCsvExportConfigPanelContent::new();
        Self { content }
    }

    /// Returns a reference to the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        // AkhCsvExportConfigPanelContent extends gtk::Box, so we can
        // safely downcast it to get the Box reference.
        self.content.as_ref()
    }

    /// Returns the current CSV options from the panel controls.
    ///
    /// Returns an error if "Other" is selected but the custom delimiter
    /// entry is empty or contains an invalid value.
    pub(crate) fn options(&self) -> Result<CsvExportOptions, CsvPanelError> {
        let delimiter = self.selected_delimiter()?;
        let include_headers = self.content.imp().headers_check.is_active();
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
        self.content.imp().headers_check.set_active(options.include_headers);
        self.set_quote_style(options.quote_style);
    }

    /// Returns the preferred filename suffix for the currently selected delimiter.
    ///
    /// - Comma → `.csv`
    /// - Tab → `.tsv`
    /// - Pipe → `.psv`
    /// - Custom → `.csv`
    pub(crate) fn preferred_suffix(&self) -> String {
        match self.active_delimiter_variant() {
            DelimiterVariant::Comma => ".csv",
            DelimiterVariant::Tab => ".tsv",
            DelimiterVariant::Pipe => ".psv",
            DelimiterVariant::Other => ".csv",
        }
        .to_string()
    }

    // --- Internal helpers ---

    /// Which delimiter variant is currently active in the UI.
    fn active_delimiter_variant(&self) -> DelimiterVariant {
        let imp = self.content.imp();
        if imp.comma_delimiter.is_active() {
            DelimiterVariant::Comma
        } else if imp.tab_delimiter.is_active() {
            DelimiterVariant::Tab
        } else if imp.pipe_delimiter.is_active() {
            DelimiterVariant::Pipe
        } else {
            DelimiterVariant::Other
        }
    }

    /// Resolves the active delimiter byte, validating custom input.
    fn selected_delimiter(&self) -> Result<u8, CsvPanelError> {
        match self.active_delimiter_variant() {
            DelimiterVariant::Comma => Ok(b','),
            DelimiterVariant::Tab => Ok(b'\t'),
            DelimiterVariant::Pipe => Ok(b'|'),
            DelimiterVariant::Other => {
                let text = self.content.imp().custom_delimiter_entry.text();
                if text.is_empty() {
                    return Err(CsvPanelError::EmptyCustomDelimiter);
                }
                parse_csv_delimiter(text.as_str())
                    .map_err(|msg| CsvPanelError::InvalidCustomDelimiter(msg))
            }
        }
    }

    /// Reads the quote style from the combo box selection.
    fn selected_quote_style(&self) -> CsvQuoteStyle {
        match self.content.imp().quote_combo.active_id().as_deref() {
            Some("always") => CsvQuoteStyle::Always,
            Some("never") => CsvQuoteStyle::Never,
            Some("non-numeric") => CsvQuoteStyle::NonNumeric,
            _ => CsvQuoteStyle::Necessary,
        }
    }

    /// Sets the active delimiter radio button based on a byte value.
    fn set_delimiter(&self, delimiter: u8) {
        let imp = self.content.imp();
        match delimiter {
            b',' => imp.comma_delimiter.set_active(true),
            b'\t' => imp.tab_delimiter.set_active(true),
            b'|' => imp.pipe_delimiter.set_active(true),
            _ => {
                imp.other_delimiter.set_active(true);
                imp.custom_delimiter_entry
                    .set_text(std::str::from_utf8(&[delimiter]).unwrap_or(""));
            }
        }
    }

    /// Sets the combo box to the matching quote style ID.
    fn set_quote_style(&self, style: CsvQuoteStyle) {
        let id = match style {
            CsvQuoteStyle::Necessary => "necessary",
            CsvQuoteStyle::Always => "always",
            CsvQuoteStyle::Never => "never",
            CsvQuoteStyle::NonNumeric => "non-numeric",
        };
        self.content.imp().quote_combo.set_active_id(Some(id));
    }
}

/// Identifies which delimiter radio button is active.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DelimiterVariant {
    Comma,
    Tab,
    Pipe,
    Other,
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies the panel defaults to comma delimiter, headers enabled, and Necessary quote style.
    #[gtk::test]
    fn csv_export_config_panel_defaults_to_comma_headers_and_necessary_quote_style() {
        let panel = AkhCsvExportConfigPanel::new();
        let options = panel
            .options()
            .expect("Default panel state should produce valid CSV options.");

        assert_eq!(
            options.delimiter,
            b',',
            "The delimiter should default to comma."
        );
        assert!(
            options.include_headers,
            "Headers should be included by default."
        );
        assert_eq!(
            options.quote_style,
            CsvQuoteStyle::Necessary,
            "Quote style should default to Necessary."
        );
    }

    /// Verifies the panel reports `.tsv` for tab and `.psv` for pipe delimiters.
    #[gtk::test]
    fn csv_export_config_panel_returns_tsv_and_psv_suffixes_for_tab_and_pipe_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        // Select tab delimiter
        panel.content.imp().tab_delimiter.set_active(true);
        assert_eq!(
            panel.preferred_suffix(),
            ".tsv",
            "Tab delimiter should report .tsv as the preferred suffix."
        );

        // Select pipe delimiter
        panel.content.imp().pipe_delimiter.set_active(true);
        assert_eq!(
            panel.preferred_suffix(),
            ".psv",
            "Pipe delimiter should report .psv as the preferred suffix."
        );
    }

    /// Verifies comma and custom delimiters both report `.csv` as the preferred suffix.
    #[gtk::test]
    fn csv_export_config_panel_returns_csv_suffix_for_comma_and_custom_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        // Comma is the default
        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Comma delimiter should report .csv as the preferred suffix."
        );

        // Select custom delimiter and enter a valid character
        panel.content.imp().other_delimiter.set_active(true);
        panel
            .content
            .imp()
            .custom_delimiter_entry
            .set_text(";");
        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Custom delimiter should also report .csv as the preferred suffix."
        );
    }

    /// Verifies the panel returns the correct suffixes for different delimiters.
    #[gtk::test]
    fn csv_export_config_panel_returns_correct_suffixes() {
        let panel = AkhCsvExportConfigPanel::new();

        // Comma is the default
        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Comma delimiter should report .csv as the preferred suffix."
        );

        // Select tab delimiter
        panel.content.imp().tab_delimiter.set_active(true);
        assert_eq!(
            panel.preferred_suffix(),
            ".tsv",
            "Tab delimiter should report .tsv as the preferred suffix."
        );

        // Select pipe delimiter
        panel.content.imp().pipe_delimiter.set_active(true);
        assert_eq!(
            panel.preferred_suffix(),
            ".psv",
            "Pipe delimiter should report .psv as the preferred suffix."
        );

        // Select custom delimiter
        panel.content.imp().other_delimiter.set_active(true);
        assert_eq!(
            panel.preferred_suffix(),
            ".csv",
            "Custom delimiter should report .csv as the preferred suffix."
        );
    }

    /// Verifies that selecting "Other" with an empty delimiter entry returns a validation error.
    #[gtk::test]
    fn csv_export_config_panel_rejects_empty_custom_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        // Select custom delimiter but leave the entry empty
        panel.content.imp().other_delimiter.set_active(true);
        panel
            .content
            .imp()
            .custom_delimiter_entry
            .set_text("");

        let result = panel.options();
        assert!(
            result.is_err(),
            "Reading options with an empty custom delimiter should return an error."
        );
        assert_eq!(
            result.unwrap_err(),
            CsvPanelError::EmptyCustomDelimiter,
            "The error should be EmptyCustomDelimiter, not a generic failure."
        );
    }
}
