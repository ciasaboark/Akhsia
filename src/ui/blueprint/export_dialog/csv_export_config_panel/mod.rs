//! Reusable Blueprint-backed CSV export configuration panel.
//!
//! This widget owns the CSV-specific export controls that appear inside the
//! export dialog shell. The shell listens for the panel's suffix notifications
//! so it can keep the filename extension aligned with the active delimiter.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::app_settings::{ExportPanelSettings, ExportSettingValue};
use crate::export::csv::{CsvExportOptions, CsvQuoteStyle, parse_csv_delimiter};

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

const KEY_DELIMITER_CHOICE: &str = "delimiter_choice";
const KEY_CUSTOM_DELIMITER: &str = "custom_delimiter";
const KEY_INCLUDE_HEADERS: &str = "include_headers";
const KEY_QUOTE_STYLE: &str = "quote_style";
const KEY_ENCODING: &str = "encoding";
const KEY_INCLUDE_BOM: &str = "include_bom";
const KEY_RAW_VALUES: &str = "raw_values";
const VALUE_DELIMITER_COMMA: &str = "comma";
const VALUE_DELIMITER_TAB: &str = "tab";
const VALUE_DELIMITER_PIPE: &str = "pipe";
const VALUE_DELIMITER_CUSTOM: &str = "custom";
const VALUE_QUOTE_NECESSARY: &str = "necessary";
const VALUE_QUOTE_ALWAYS: &str = "always";
const VALUE_QUOTE_NON_NUMERIC: &str = "non_numeric";
const VALUE_QUOTE_NEVER: &str = "never";
const VALUE_ENCODING_UTF8: &str = "UTF-8";
const VALUE_ENCODING_UTF16: &str = "UTF-16";
const VALUE_ENCODING_ASCII: &str = "ASCII";

/// Returns the default keyed settings used by the CSV panel.
pub(crate) fn default_settings() -> ExportPanelSettings {
    let mut settings = ExportPanelSettings::default();
    settings.set(
        KEY_DELIMITER_CHOICE,
        ExportSettingValue::String(VALUE_DELIMITER_COMMA.to_string()),
    );
    settings.set(
        KEY_CUSTOM_DELIMITER,
        ExportSettingValue::OptionalString(None),
    );
    settings.set(KEY_INCLUDE_HEADERS, ExportSettingValue::Bool(true));
    settings.set(
        KEY_QUOTE_STYLE,
        ExportSettingValue::String(VALUE_QUOTE_NECESSARY.to_string()),
    );
    settings.set(
        KEY_ENCODING,
        ExportSettingValue::String(VALUE_ENCODING_UTF8.to_string()),
    );
    settings.set(KEY_INCLUDE_BOM, ExportSettingValue::Bool(false));
    settings.set(KEY_RAW_VALUES, ExportSettingValue::Bool(false));
    settings
}

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the CSV configuration layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/export_dialog/csv_export_config_panel/csv_export_config_panel.blp"
    )]
    pub struct AkhCsvExportConfigPanelContent {
        #[template_child]
        pub delimiter_dropdown: TemplateChild<gtk::DropDown>,
        #[template_child]
        pub custom_delimiter_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub custom_delimiter_error_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub custom_delimiter_error_label: TemplateChild<gtk::Label>,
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
        #[template_child]
        pub raw_values_switch: TemplateChild<gtk::Switch>,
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
    settings_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(ExportPanelSettings)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
}

impl AkhCsvExportConfigPanel {
    /// Constructs a new CSV export configuration panel with the default state.
    pub(crate) fn new() -> Self {
        let content = AkhCsvExportConfigPanelContent::new();
        let panel = Self {
            content,
            suffix_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            settings_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
            validity_changed_callbacks: Rc::new(RefCell::new(Vec::new())),
        };
        panel.set_settings(&default_settings());
        panel.install_internal_handlers();
        panel
    }

    /// Returns a reference to the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the underlying Blueprint-backed CSV content widget.
    pub(crate) fn content(&self) -> &AkhCsvExportConfigPanelContent {
        &self.content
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

    /// Connects a listener for keyed CSV settings changes.
    ///
    /// The listener is invoked immediately with the current keyed settings and
    /// again whenever any control changes.
    pub(crate) fn connect_settings_changed<F: Fn(ExportPanelSettings) + 'static>(
        &self,
        callback: F,
    ) {
        self.settings_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_settings_changed();
    }

    /// Connects a listener for CSV panel validity changes.
    ///
    /// The listener is invoked immediately with the current validity and then
    /// again whenever the CSV panel becomes valid or invalid.
    pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        self.validity_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_validity_changed();
    }

    /// Emits the currently selected suffix to every registered listener.
    pub(crate) fn emit_suffix_changed(&self) {
        let suffix = self.preferred_suffix();
        for callback in self.suffix_changed_callbacks.borrow().iter() {
            callback(suffix.clone());
        }
    }

    /// Emits the current keyed settings to every registered listener.
    pub(crate) fn emit_settings_changed(&self) {
        let settings = self.settings();
        for callback in self.settings_changed_callbacks.borrow().iter() {
            callback(settings.clone());
        }
    }

    /// Emits the current CSV validity state to every registered listener.
    pub(crate) fn emit_validity_changed(&self) {
        let is_valid = self.is_valid();
        for callback in self.validity_changed_callbacks.borrow().iter() {
            callback(is_valid);
        }
    }

    /// Returns the current keyed settings for the CSV panel.
    pub(crate) fn settings(&self) -> ExportPanelSettings {
        let mut settings = ExportPanelSettings::default();
        settings.set(
            KEY_DELIMITER_CHOICE,
            ExportSettingValue::String(self.delimiter_choice_value()),
        );
        settings.set(
            KEY_CUSTOM_DELIMITER,
            ExportSettingValue::OptionalString(self.custom_delimiter_text()),
        );
        settings.set(
            KEY_INCLUDE_HEADERS,
            ExportSettingValue::Bool(self.content.imp().header_switch.is_active()),
        );
        settings.set(
            KEY_QUOTE_STYLE,
            ExportSettingValue::String(self.quote_style_value()),
        );
        settings.set(
            KEY_ENCODING,
            ExportSettingValue::String(self.encoding_value()),
        );
        settings.set(
            KEY_INCLUDE_BOM,
            ExportSettingValue::Bool(self.content.imp().bom_switch.is_active()),
        );
        settings.set(
            KEY_RAW_VALUES,
            ExportSettingValue::Bool(self.content.imp().raw_values_switch.is_active()),
        );
        settings
    }

    /// Applies keyed settings to the CSV panel controls.
    pub(crate) fn set_settings(&self, settings: &ExportPanelSettings) {
        let saved_choice = Self::string_setting(settings, KEY_DELIMITER_CHOICE);
        let saved_custom_delimiter = Self::optional_string_setting(settings, KEY_CUSTOM_DELIMITER);
        let delimiter_choice = match saved_choice.as_deref() {
            Some(VALUE_DELIMITER_TAB)
            | Some(VALUE_DELIMITER_PIPE)
            | Some(VALUE_DELIMITER_COMMA) => saved_choice.as_deref(),
            Some(VALUE_DELIMITER_CUSTOM)
                if saved_custom_delimiter
                    .as_deref()
                    .is_some_and(|text| parse_csv_delimiter(text).is_ok()) =>
            {
                Some(VALUE_DELIMITER_CUSTOM)
            }
            _ => Some(VALUE_DELIMITER_COMMA),
        };

        self.set_delimiter_choice(delimiter_choice);
        self.set_custom_delimiter_text(
            if matches!(delimiter_choice, Some(VALUE_DELIMITER_CUSTOM)) {
                saved_custom_delimiter
            } else {
                None
            },
        );
        self.content
            .imp()
            .header_switch
            .set_active(Self::bool_setting(settings, KEY_INCLUDE_HEADERS, true));
        let saved_quote_style = Self::string_setting(settings, KEY_QUOTE_STYLE);
        self.set_quote_style_by_name(match saved_quote_style.as_deref() {
            Some(VALUE_QUOTE_ALWAYS) | Some(VALUE_QUOTE_NON_NUMERIC) | Some(VALUE_QUOTE_NEVER) => {
                saved_quote_style.as_deref()
            }
            _ => Some(VALUE_QUOTE_NECESSARY),
        });
        let saved_encoding = Self::string_setting(settings, KEY_ENCODING);
        self.set_encoding_by_name(match saved_encoding.as_deref() {
            Some(VALUE_ENCODING_UTF16) | Some(VALUE_ENCODING_ASCII) => saved_encoding.as_deref(),
            _ => Some(VALUE_ENCODING_UTF8),
        });
        self.content.imp().bom_switch.set_active(Self::bool_setting(
            settings,
            KEY_INCLUDE_BOM,
            false,
        ));
        self.content
            .imp()
            .raw_values_switch
            .set_active(Self::bool_setting(settings, KEY_RAW_VALUES, false));
        self.sync_custom_delimiter_visibility();
        self.sync_custom_delimiter_error();
        self.emit_validity_changed();
    }

    /// Returns the current raw keyed settings from the panel controls.
    ///
    /// The snapshot preserves the user's current selections exactly, even when
    /// the custom delimiter entry is empty or otherwise invalid.
    pub(crate) fn options(&self) -> ExportPanelSettings {
        self.settings()
    }

    /// Applies the given CSV options to the panel controls.
    pub(crate) fn set_options(&self, options: &CsvExportOptions) {
        let mut settings = default_settings();
        settings.set(
            KEY_DELIMITER_CHOICE,
            ExportSettingValue::String(match options.delimiter {
                b'\t' => VALUE_DELIMITER_TAB.to_string(),
                b'|' => VALUE_DELIMITER_PIPE.to_string(),
                b',' => VALUE_DELIMITER_COMMA.to_string(),
                _ => VALUE_DELIMITER_CUSTOM.to_string(),
            }),
        );
        settings.set(
            KEY_CUSTOM_DELIMITER,
            ExportSettingValue::OptionalString(
                (options.delimiter != b','
                    && options.delimiter != b'\t'
                    && options.delimiter != b'|')
                    .then(|| {
                        std::str::from_utf8(&[options.delimiter])
                            .unwrap_or("")
                            .to_string()
                    }),
            ),
        );
        settings.set(
            KEY_INCLUDE_HEADERS,
            ExportSettingValue::Bool(options.include_headers),
        );
        settings.set(KEY_RAW_VALUES, ExportSettingValue::Bool(options.raw_values));
        settings.set(
            KEY_QUOTE_STYLE,
            ExportSettingValue::String(match options.quote_style {
                CsvQuoteStyle::Necessary => VALUE_QUOTE_NECESSARY.to_string(),
                CsvQuoteStyle::Always => VALUE_QUOTE_ALWAYS.to_string(),
                CsvQuoteStyle::NonNumeric => VALUE_QUOTE_NON_NUMERIC.to_string(),
                CsvQuoteStyle::Never => VALUE_QUOTE_NEVER.to_string(),
            }),
        );
        self.set_settings(&settings);
    }

    /// Converts keyed settings into concrete CSV export options.
    pub(crate) fn options_from_settings(
        settings: &ExportPanelSettings,
    ) -> Result<CsvExportOptions, CsvPanelError> {
        let delimiter_choice = Self::delimiter_choice_from_settings(settings);
        let include_headers = Self::bool_setting(settings, KEY_INCLUDE_HEADERS, true);
        let raw_values = Self::bool_setting(settings, KEY_RAW_VALUES, false);
        let quote_style = Self::quote_style_from_settings(settings);

        let delimiter = match delimiter_choice {
            CsvDelimiterChoice::Comma => b',',
            CsvDelimiterChoice::Tab => b'\t',
            CsvDelimiterChoice::Pipe => b'|',
            CsvDelimiterChoice::Custom => {
                let Some(text) = Self::optional_string_setting(settings, KEY_CUSTOM_DELIMITER)
                else {
                    return Ok(CsvExportOptions {
                        delimiter: b',',
                        include_headers,
                        quote_style,
                        raw_values,
                    });
                };
                parse_csv_delimiter(&text).unwrap_or(b',')
            }
        };

        Ok(CsvExportOptions {
            delimiter,
            include_headers,
            quote_style,
            raw_values,
        })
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

    /// Returns the active delimiter choice from keyed settings or the default.
    fn delimiter_choice_from_settings(settings: &ExportPanelSettings) -> CsvDelimiterChoice {
        match settings
            .get(KEY_DELIMITER_CHOICE)
            .and_then(|value| value.as_str())
        {
            Some(VALUE_DELIMITER_TAB) => CsvDelimiterChoice::Tab,
            Some(VALUE_DELIMITER_PIPE) => CsvDelimiterChoice::Pipe,
            Some(VALUE_DELIMITER_CUSTOM)
                if settings
                    .get(KEY_CUSTOM_DELIMITER)
                    .and_then(|value| value.as_optional_string())
                    .flatten()
                    .is_some() =>
            {
                CsvDelimiterChoice::Custom
            }
            Some(VALUE_DELIMITER_CUSTOM) => CsvDelimiterChoice::Comma,
            _ => CsvDelimiterChoice::Comma,
        }
    }

    /// Returns the currently selected delimiter choice as a serializable string.
    fn delimiter_choice_value(&self) -> String {
        match self.active_delimiter_choice() {
            CsvDelimiterChoice::Comma => VALUE_DELIMITER_COMMA,
            CsvDelimiterChoice::Tab => VALUE_DELIMITER_TAB,
            CsvDelimiterChoice::Pipe => VALUE_DELIMITER_PIPE,
            CsvDelimiterChoice::Custom => VALUE_DELIMITER_CUSTOM,
        }
        .to_string()
    }

    /// Returns the currently selected quote style as a serializable string.
    fn quote_style_value(&self) -> String {
        match self.selected_quote_style() {
            CsvQuoteStyle::Necessary => VALUE_QUOTE_NECESSARY,
            CsvQuoteStyle::Always => VALUE_QUOTE_ALWAYS,
            CsvQuoteStyle::NonNumeric => VALUE_QUOTE_NON_NUMERIC,
            CsvQuoteStyle::Never => VALUE_QUOTE_NEVER,
        }
        .to_string()
    }

    /// Returns the currently selected encoding as a serializable string.
    fn encoding_value(&self) -> String {
        match self.content.imp().encoding_dropdown.selected() {
            1 => VALUE_ENCODING_UTF16,
            2 => VALUE_ENCODING_ASCII,
            _ => VALUE_ENCODING_UTF8,
        }
        .to_string()
    }

    /// Returns the current custom delimiter entry text when the field is visible.
    fn custom_delimiter_text(&self) -> Option<String> {
        if matches!(self.active_delimiter_choice(), CsvDelimiterChoice::Custom) {
            Some(self.content.imp().custom_delimiter_entry.text().to_string())
        } else {
            None
        }
    }

    /// Chooses the dropdown value that matches a saved delimiter key.
    fn set_delimiter_choice(&self, delimiter_choice: Option<&str>) {
        let choice = match delimiter_choice {
            Some(VALUE_DELIMITER_TAB) => 1,
            Some(VALUE_DELIMITER_PIPE) => 2,
            Some(VALUE_DELIMITER_CUSTOM) => 3,
            _ => 0,
        };
        self.content.imp().delimiter_dropdown.set_selected(choice);
    }

    /// Restores the custom delimiter entry value when a custom delimiter was saved.
    fn set_custom_delimiter_text(&self, custom_delimiter: Option<String>) {
        if let Some(text) = custom_delimiter {
            self.content.imp().custom_delimiter_entry.set_text(&text);
        } else if !matches!(self.active_delimiter_choice(), CsvDelimiterChoice::Custom) {
            self.content.imp().custom_delimiter_entry.set_text("");
        }
    }

    /// Reads a boolean keyed setting from the supplied panel settings.
    fn bool_setting(settings: &ExportPanelSettings, key: &str, default: bool) -> bool {
        settings
            .get(key)
            .and_then(|value| value.as_bool())
            .unwrap_or(default)
    }

    /// Reads a string keyed setting from the supplied panel settings.
    fn string_setting(settings: &ExportPanelSettings, key: &str) -> Option<String> {
        settings
            .get(key)
            .and_then(|value| value.as_str().map(ToOwned::to_owned))
    }

    /// Reads an optional string keyed setting from the supplied panel settings.
    fn optional_string_setting(settings: &ExportPanelSettings, key: &str) -> Option<String> {
        settings
            .get(key)
            .and_then(|value| value.as_optional_string())
            .flatten()
            .map(ToOwned::to_owned)
    }

    /// Returns the quote-style setting from keyed settings or the default.
    fn quote_style_from_settings(settings: &ExportPanelSettings) -> CsvQuoteStyle {
        match Self::string_setting(settings, KEY_QUOTE_STYLE).as_deref() {
            Some(VALUE_QUOTE_ALWAYS) => CsvQuoteStyle::Always,
            Some(VALUE_QUOTE_NON_NUMERIC) => CsvQuoteStyle::NonNumeric,
            Some(VALUE_QUOTE_NEVER) => CsvQuoteStyle::Never,
            _ => CsvQuoteStyle::Necessary,
        }
    }

    /// Chooses the quote-style dropdown value that matches a saved name.
    fn set_quote_style_by_name(&self, quote_style: Option<&str>) {
        let selected = match quote_style {
            Some(VALUE_QUOTE_ALWAYS) => 1,
            Some(VALUE_QUOTE_NON_NUMERIC) => 2,
            Some(VALUE_QUOTE_NEVER) => 3,
            _ => 0,
        };
        self.content
            .imp()
            .quote_style_dropdown
            .set_selected(selected);
    }

    /// Chooses the encoding dropdown value that matches a saved name.
    fn set_encoding_by_name(&self, encoding: Option<&str>) {
        let selected = match encoding {
            Some(VALUE_ENCODING_UTF16) => 1,
            Some(VALUE_ENCODING_ASCII) => 2,
            _ => 0,
        };
        self.content.imp().encoding_dropdown.set_selected(selected);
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

                parse_csv_delimiter(text.as_str()).map_err(CsvPanelError::InvalidCustomDelimiter)
            }
        }
    }

    /// Returns whether the current CSV control state is valid.
    pub(crate) fn is_valid(&self) -> bool {
        self.validation_message().is_none()
    }

    /// Returns the inline validation message for the CSV panel, if any.
    fn validation_message(&self) -> Option<String> {
        match self.selected_delimiter() {
            Ok(_) => None,
            Err(CsvPanelError::EmptyCustomDelimiter) => {
                Some(String::from("Enter a custom delimiter."))
            }
            Err(CsvPanelError::InvalidCustomDelimiter(error)) => Some(error),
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
        self.content
            .imp()
            .quote_style_dropdown
            .set_selected(selected);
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
        self.sync_custom_delimiter_error();
    }

    /// Keeps the custom-delimiter error row aligned with the current validity state.
    fn sync_custom_delimiter_error(&self) {
        let message = self.validation_message();
        self.content
            .imp()
            .custom_delimiter_error_box
            .set_visible(message.is_some());
        self.content
            .imp()
            .custom_delimiter_error_label
            .set_text(message.as_deref().unwrap_or(""));
    }

    /// Installs internal listeners that keep the Blueprint layout responsive.
    fn install_internal_handlers(&self) {
        let panel = self.clone();
        self.content
            .imp()
            .delimiter_dropdown
            .connect_selected_notify(move |_| {
                panel.sync_custom_delimiter_visibility();
                panel.sync_custom_delimiter_error();
                panel.emit_suffix_changed();
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .custom_delimiter_entry
            .connect_changed(move |_| {
                panel.sync_custom_delimiter_error();
                panel.emit_suffix_changed();
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .header_switch
            .connect_active_notify(move |_| {
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .quote_style_dropdown
            .connect_selected_notify(move |_| {
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .encoding_dropdown
            .connect_selected_notify(move |_| {
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .bom_switch
            .connect_active_notify(move |_| {
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .raw_values_switch
            .connect_active_notify(move |_| {
                panel.emit_settings_changed();
                panel.emit_validity_changed();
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
        let options = panel.options();

        assert_eq!(
            options
                .get(KEY_DELIMITER_CHOICE)
                .and_then(|value| value.as_str()),
            Some(VALUE_DELIMITER_COMMA),
            "The default delimiter choice should be comma."
        );
        assert!(
            options
                .get(KEY_INCLUDE_HEADERS)
                .and_then(|value| value.as_bool())
                .unwrap_or(false),
            "Headers should be enabled by default."
        );
        assert_eq!(
            options
                .get(KEY_QUOTE_STYLE)
                .and_then(|value| value.as_str()),
            Some(VALUE_QUOTE_NECESSARY),
            "The quote style should default to Necessary."
        );
    }

    /// Verifies the keyed CSV settings mirror the panel's built-in defaults.
    #[gtk::test]
    fn csv_export_config_panel_defaults_to_keyed_settings() {
        let panel = AkhCsvExportConfigPanel::new();

        assert_eq!(
            panel.settings(),
            default_settings(),
            "The keyed CSV settings should match the panel's built-in defaults."
        );
    }

    /// Verifies invalid saved keyed values fall back to the CSV panel defaults.
    #[gtk::test]
    fn csv_export_config_panel_falls_back_to_defaults_for_invalid_saved_values() {
        let panel = AkhCsvExportConfigPanel::new();
        let mut settings = ExportPanelSettings::default();
        settings.set(
            KEY_DELIMITER_CHOICE,
            ExportSettingValue::String(String::from("not-a-valid-choice")),
        );
        settings.set(
            KEY_CUSTOM_DELIMITER,
            ExportSettingValue::OptionalString(None),
        );
        settings.set(
            KEY_INCLUDE_HEADERS,
            ExportSettingValue::String(String::from("false")),
        );
        settings.set(
            KEY_QUOTE_STYLE,
            ExportSettingValue::String(String::from("invalid")),
        );
        settings.set(
            KEY_ENCODING,
            ExportSettingValue::String(String::from("invalid")),
        );
        settings.set(
            KEY_INCLUDE_BOM,
            ExportSettingValue::String(String::from("invalid")),
        );

        panel.set_settings(&settings);

        assert_eq!(
            panel.content.imp().delimiter_dropdown.selected(),
            0,
            "Invalid delimiter choices should fall back to the comma default."
        );
        assert!(
            !panel.content.imp().custom_delimiter_box.is_visible(),
            "The custom delimiter row should stay hidden when the saved choice is invalid."
        );
        assert!(
            panel.content.imp().header_switch.is_active(),
            "Missing or invalid header values should fall back to enabled."
        );
        assert_eq!(
            panel.content.imp().quote_style_dropdown.selected(),
            0,
            "Invalid quote styles should fall back to Necessary."
        );
        assert_eq!(
            panel.content.imp().encoding_dropdown.selected(),
            0,
            "Invalid encodings should fall back to UTF-8."
        );
        assert!(
            !panel.content.imp().bom_switch.is_active(),
            "Invalid BOM values should fall back to disabled."
        );
    }

    /// Verifies the panel reports `.tsv` and `.psv` for tab and pipe delimiters.
    #[gtk::test]
    fn csv_export_config_panel_returns_tsv_and_psv_suffixes_for_tab_and_pipe_delimiters() {
        let panel = AkhCsvExportConfigPanel::new();

        panel.content.imp().delimiter_dropdown.set_selected(1);
        assert_eq!(panel.preferred_suffix(), ".tsv", "Tab should map to .tsv.");

        panel.content.imp().delimiter_dropdown.set_selected(2);
        assert_eq!(panel.preferred_suffix(), ".psv", "Pipe should map to .psv.");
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

    /// Verifies the keyed settings callback emits the current map immediately and on changes.
    #[gtk::test]
    fn csv_export_config_panel_emits_keyed_settings_changes() {
        let panel = AkhCsvExportConfigPanel::new();
        let settings_snapshots = Rc::new(RefCell::new(Vec::<ExportPanelSettings>::new()));

        let snapshots_for_callback = settings_snapshots.clone();
        panel.connect_settings_changed(move |settings| {
            snapshots_for_callback.borrow_mut().push(settings);
        });

        assert_eq!(
            settings_snapshots
                .borrow()
                .last()
                .and_then(|settings| settings.get(KEY_DELIMITER_CHOICE))
                .and_then(|value| value.as_str()),
            Some(VALUE_DELIMITER_COMMA),
            "Connecting the listener should immediately emit the current keyed settings."
        );

        panel.content.imp().delimiter_dropdown.set_selected(1);
        assert_eq!(
            settings_snapshots
                .borrow()
                .last()
                .and_then(|settings| settings.get(KEY_DELIMITER_CHOICE))
                .and_then(|value| value.as_str()),
            Some(VALUE_DELIMITER_TAB),
            "Changing the delimiter should update the emitted keyed settings."
        );
    }

    /// Verifies that selecting custom delimiters without a value falls back to the comma default.
    #[gtk::test]
    fn csv_export_config_panel_defaults_empty_custom_delimiters_to_comma() {
        let panel = AkhCsvExportConfigPanel::new();
        panel.content.imp().delimiter_dropdown.set_selected(3);
        panel.content.imp().custom_delimiter_entry.set_text("");

        let settings = panel.options();
        assert_eq!(
            settings
                .get(KEY_DELIMITER_CHOICE)
                .and_then(|value| value.as_str()),
            Some(VALUE_DELIMITER_CUSTOM),
            "The raw snapshot should preserve the custom delimiter choice."
        );
        assert_eq!(
            settings
                .get(KEY_CUSTOM_DELIMITER)
                .and_then(|value| value.as_optional_string())
                .flatten(),
            Some(""),
            "The raw snapshot should preserve the empty custom delimiter text."
        );
        assert!(
            !panel.is_valid(),
            "An empty custom delimiter should still be considered invalid."
        );
    }

    /// Verifies the panel reports its validity immediately and toggles invalid when custom input is empty.
    #[gtk::test]
    fn csv_export_config_panel_emits_validity_changes_for_custom_delimiter_state() {
        let panel = AkhCsvExportConfigPanel::new();
        let validity_states = Rc::new(RefCell::new(Vec::<bool>::new()));

        let states_for_callback = validity_states.clone();
        panel.connect_validity_changed(move |is_valid| {
            states_for_callback.borrow_mut().push(is_valid);
        });

        assert_eq!(
            validity_states.borrow().as_slice(),
            &[true],
            "Connecting the listener should immediately report the default valid state."
        );

        panel.content.imp().delimiter_dropdown.set_selected(3);
        panel.content.imp().custom_delimiter_entry.set_text("");

        assert_eq!(
            validity_states.borrow().last().copied(),
            Some(false),
            "An empty custom delimiter should mark the panel invalid."
        );
        assert!(
            panel.content.imp().custom_delimiter_error_box.is_visible(),
            "The custom delimiter error row should become visible when the panel is invalid."
        );
        assert_eq!(
            panel
                .content
                .imp()
                .custom_delimiter_error_label
                .text()
                .as_str(),
            "Enter a custom delimiter.",
            "The inline error message should tell the user to enter a delimiter."
        );

        panel.content.imp().custom_delimiter_entry.set_text(";");

        assert_eq!(
            validity_states.borrow().last().copied(),
            Some(true),
            "Entering a valid delimiter should restore the valid state."
        );
        assert!(
            !panel.content.imp().custom_delimiter_error_box.is_visible(),
            "The custom delimiter error row should hide once the delimiter is valid."
        );
    }
}
