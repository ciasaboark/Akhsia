//! Reusable Blueprint-backed XLSX export configuration panel.
//!
//! The dialog shell keeps the XLSX widget alive even when CSV is active so it
//! can swap the panel in immediately when the user changes the export format.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::app_settings::{ExportPanelSettings, ExportSettingValue};

const KEY_AUTOFIT_COLUMNS: &str = "autofit_columns";
const KEY_APPLY_FORMATTING: &str = "apply_basic_formatting";
const KEY_INCLUDE_DATA_TYPES: &str = "include_data_types";
const KEY_RAW_VALUES: &str = "raw_values";

/// Returns the default keyed settings used by the XLSX panel.
pub(crate) fn default_settings() -> ExportPanelSettings {
    let mut settings = ExportPanelSettings::default();
    settings.set(KEY_AUTOFIT_COLUMNS, ExportSettingValue::Bool(true));
    settings.set(KEY_APPLY_FORMATTING, ExportSettingValue::Bool(true));
    settings.set(KEY_INCLUDE_DATA_TYPES, ExportSettingValue::Bool(true));
    settings.set(KEY_RAW_VALUES, ExportSettingValue::Bool(false));
    settings
}

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the XLSX configuration layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(
        file = "src/ui/blueprint/export_dialog/xlsx_export_config_panel/xlsx_export_config_panel.blp"
    )]
    pub struct AkhXlsxExportConfigPanelContent {
        #[template_child]
        pub autofit_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub formatting_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub data_types_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub raw_values_switch: TemplateChild<gtk::Switch>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhXlsxExportConfigPanelContent {
        const NAME: &'static str = "AkhXlsxExportConfigPanelContent";
        type Type = super::AkhXlsxExportConfigPanelContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
        }
    }

    impl ObjectImpl for AkhXlsxExportConfigPanelContent {}
    impl WidgetImpl for AkhXlsxExportConfigPanelContent {}
    impl BoxImpl for AkhXlsxExportConfigPanelContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for XLSX export configuration.
    pub struct AkhXlsxExportConfigPanelContent(ObjectSubclass<imp::AkhXlsxExportConfigPanelContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhXlsxExportConfigPanelContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }
}

/// Reusable XLSX export configuration panel wrapper.
#[derive(Clone)]
pub(crate) struct AkhXlsxExportConfigPanel {
    content: AkhXlsxExportConfigPanelContent,
    suffix_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(String)>>>>,
    settings_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(ExportPanelSettings)>>>>,
    validity_changed_callbacks: Rc<RefCell<Vec<Box<dyn Fn(bool)>>>>,
}

impl AkhXlsxExportConfigPanel {
    /// Constructs a new XLSX export configuration panel with the recommended defaults.
    pub(crate) fn new() -> Self {
        let content = AkhXlsxExportConfigPanelContent::new();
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

    /// Returns the underlying Blueprint-backed XLSX content widget.
    pub(crate) fn content(&self) -> &AkhXlsxExportConfigPanelContent {
        &self.content
    }

    /// Connects a listener for filename suffix changes.
    ///
    /// The panel currently always reports `.xlsx`, but it still emits the
    /// suffix immediately and again whenever any workbook option changes.
    pub(crate) fn connect_suffix_changed<F: Fn(String) + 'static>(&self, callback: F) {
        self.suffix_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_suffix_changed();
    }

    /// Connects a listener for keyed XLSX settings changes.
    ///
    /// The listener is invoked immediately with the current keyed settings and
    /// again whenever any workbook option changes.
    pub(crate) fn connect_settings_changed<F: Fn(ExportPanelSettings) + 'static>(
        &self,
        callback: F,
    ) {
        self.settings_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_settings_changed();
    }

    /// Connects a listener for XLSX panel validity changes.
    ///
    /// The listener is invoked immediately with the current validity and then
    /// again whenever one of the XLSX controls changes.
    pub(crate) fn connect_validity_changed<F: Fn(bool) + 'static>(&self, callback: F) {
        self.validity_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_validity_changed();
    }

    /// Emits the current suffix to every registered listener.
    pub(crate) fn emit_suffix_changed(&self) {
        for callback in self.suffix_changed_callbacks.borrow().iter() {
            callback(String::from(".xlsx"));
        }
    }

    /// Emits the current keyed settings to every registered listener.
    pub(crate) fn emit_settings_changed(&self) {
        let settings = self.settings();
        for callback in self.settings_changed_callbacks.borrow().iter() {
            callback(settings.clone());
        }
    }

    /// Emits the current XLSX validity state to every registered listener.
    pub(crate) fn emit_validity_changed(&self) {
        for callback in self.validity_changed_callbacks.borrow().iter() {
            callback(self.is_valid());
        }
    }

    /// Returns the current keyed settings for the XLSX panel.
    pub(crate) fn settings(&self) -> ExportPanelSettings {
        let mut settings = ExportPanelSettings::default();
        settings.set(
            KEY_AUTOFIT_COLUMNS,
            ExportSettingValue::Bool(self.autofit_enabled()),
        );
        settings.set(
            KEY_APPLY_FORMATTING,
            ExportSettingValue::Bool(self.formatting_enabled()),
        );
        settings.set(
            KEY_INCLUDE_DATA_TYPES,
            ExportSettingValue::Bool(self.data_types_enabled()),
        );
        settings.set(
            KEY_RAW_VALUES,
            ExportSettingValue::Bool(self.raw_values_enabled()),
        );
        settings
    }

    /// Returns whether saved settings ask for the raw, unformatted values.
    pub(crate) fn raw_values_from_settings(settings: &ExportPanelSettings) -> bool {
        settings
            .get(KEY_RAW_VALUES)
            .and_then(|value| value.as_bool())
            .unwrap_or(false)
    }

    /// Applies keyed settings to the XLSX panel controls.
    pub(crate) fn set_settings(&self, settings: &ExportPanelSettings) {
        self.content
            .imp()
            .autofit_switch
            .set_active(self.bool_setting(settings, KEY_AUTOFIT_COLUMNS, true));
        self.content
            .imp()
            .formatting_switch
            .set_active(self.bool_setting(settings, KEY_APPLY_FORMATTING, true));
        self.content
            .imp()
            .data_types_switch
            .set_active(self.bool_setting(settings, KEY_INCLUDE_DATA_TYPES, true));
        self.content
            .imp()
            .raw_values_switch
            .set_active(self.bool_setting(settings, KEY_RAW_VALUES, false));
        self.emit_validity_changed();
    }

    /// Returns whether the raw values switch is enabled.
    pub(crate) fn raw_values_enabled(&self) -> bool {
        self.content.imp().raw_values_switch.is_active()
    }

    /// Returns whether the auto-fit switch is enabled.
    pub(crate) fn autofit_enabled(&self) -> bool {
        self.content.imp().autofit_switch.is_active()
    }

    /// Returns whether basic formatting is enabled.
    pub(crate) fn formatting_enabled(&self) -> bool {
        self.content.imp().formatting_switch.is_active()
    }

    /// Returns whether data types preservation is enabled.
    pub(crate) fn data_types_enabled(&self) -> bool {
        self.content.imp().data_types_switch.is_active()
    }

    /// Returns whether the current XLSX control state is valid.
    pub(crate) fn is_valid(&self) -> bool {
        true
    }

    /// Reads a boolean keyed setting from the supplied panel settings.
    fn bool_setting(&self, settings: &ExportPanelSettings, key: &str, default: bool) -> bool {
        settings
            .get(key)
            .and_then(|value| value.as_bool())
            .unwrap_or(default)
    }

    /// Installs listeners that re-emit the suffix whenever a workbook option changes.
    fn install_internal_handlers(&self) {
        let panel = self.clone();
        self.content
            .imp()
            .autofit_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .formatting_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
                panel.emit_settings_changed();
                panel.emit_validity_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .data_types_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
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

    /// Verifies the panel builds with the recommended default switch states.
    #[gtk::test]
    fn xlsx_export_config_panel_defaults_to_enabled_switches() {
        let panel = AkhXlsxExportConfigPanel::new();

        assert!(
            panel.autofit_enabled(),
            "Auto-fit should be enabled by default."
        );
        assert!(
            panel.formatting_enabled(),
            "Basic formatting should be enabled by default."
        );
        assert!(
            panel.data_types_enabled(),
            "Data types preservation should be enabled by default."
        );
    }

    /// Verifies the keyed XLSX settings mirror the panel's built-in defaults.
    #[gtk::test]
    fn xlsx_export_config_panel_defaults_to_keyed_settings() {
        let panel = AkhXlsxExportConfigPanel::new();

        assert_eq!(
            panel.settings(),
            default_settings(),
            "The keyed XLSX settings should match the panel's built-in defaults."
        );
    }

    /// Verifies invalid saved keyed values fall back to the XLSX panel defaults.
    #[gtk::test]
    fn xlsx_export_config_panel_falls_back_to_defaults_for_invalid_saved_values() {
        let panel = AkhXlsxExportConfigPanel::new();
        let mut settings = ExportPanelSettings::default();
        settings.set(
            KEY_AUTOFIT_COLUMNS,
            ExportSettingValue::String(String::from("invalid")),
        );
        settings.set(
            KEY_APPLY_FORMATTING,
            ExportSettingValue::String(String::from("invalid")),
        );
        settings.set(
            KEY_INCLUDE_DATA_TYPES,
            ExportSettingValue::String(String::from("invalid")),
        );

        panel.set_settings(&settings);

        assert!(
            panel.autofit_enabled(),
            "Invalid autofit values should fall back to enabled."
        );
        assert!(
            panel.formatting_enabled(),
            "Invalid formatting values should fall back to enabled."
        );
        assert!(
            panel.data_types_enabled(),
            "Invalid data type values should fall back to enabled."
        );
    }

    /// Verifies the panel emits the XLSX suffix immediately and after a switch changes.
    #[gtk::test]
    fn xlsx_export_config_panel_emits_suffix_changes() {
        let panel = AkhXlsxExportConfigPanel::new();
        let suffixes = Rc::new(RefCell::new(Vec::<String>::new()));

        let suffixes_for_callback = suffixes.clone();
        panel.connect_suffix_changed(move |suffix| {
            suffixes_for_callback.borrow_mut().push(suffix);
        });

        assert_eq!(
            suffixes.borrow().as_slice(),
            &[".xlsx".to_string()],
            "Connecting the listener should immediately emit .xlsx."
        );

        panel.content.imp().autofit_switch.set_active(false);
        assert_eq!(
            suffixes.borrow().last().map(String::as_str),
            Some(".xlsx"),
            "The panel should continue to report .xlsx after option changes."
        );
    }

    /// Verifies the keyed settings callback emits the current map immediately and on changes.
    #[gtk::test]
    fn xlsx_export_config_panel_emits_keyed_settings_changes() {
        let panel = AkhXlsxExportConfigPanel::new();
        let settings_snapshots = Rc::new(RefCell::new(Vec::<ExportPanelSettings>::new()));

        let snapshots_for_callback = settings_snapshots.clone();
        panel.connect_settings_changed(move |settings| {
            snapshots_for_callback.borrow_mut().push(settings);
        });

        assert_eq!(
            settings_snapshots
                .borrow()
                .last()
                .and_then(|settings| settings.get(KEY_AUTOFIT_COLUMNS))
                .and_then(|value| value.as_bool()),
            Some(true),
            "Connecting the listener should immediately emit the current keyed settings."
        );

        panel.content.imp().autofit_switch.set_active(false);
        assert_eq!(
            settings_snapshots
                .borrow()
                .last()
                .and_then(|settings| settings.get(KEY_AUTOFIT_COLUMNS))
                .and_then(|value| value.as_bool()),
            Some(false),
            "Changing a workbook switch should update the emitted keyed settings."
        );
    }

    /// Verifies the panel reports its validity immediately and keeps reporting valid control states.
    #[gtk::test]
    fn xlsx_export_config_panel_emits_validity_changes() {
        let panel = AkhXlsxExportConfigPanel::new();
        let validity_states = Rc::new(RefCell::new(Vec::<bool>::new()));

        let states_for_callback = validity_states.clone();
        panel.connect_validity_changed(move |is_valid| {
            states_for_callback.borrow_mut().push(is_valid);
        });

        assert_eq!(
            validity_states.borrow().as_slice(),
            &[true],
            "Connecting the listener should immediately report that the default XLSX panel is valid."
        );

        panel.content.imp().autofit_switch.set_active(false);
        assert_eq!(
            validity_states.borrow().last().copied(),
            Some(true),
            "Changing XLSX options should continue to report a valid state."
        );
    }
}
