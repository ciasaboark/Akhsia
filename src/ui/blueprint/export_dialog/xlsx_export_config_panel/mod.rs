//! Reusable Blueprint-backed XLSX export configuration panel.
//!
//! The dialog shell keeps the XLSX widget alive even when CSV is active so it
//! can swap the panel in immediately when the user changes the export format.

use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

/// Private module containing the Blueprint-backed widget subclass.
pub(crate) mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the XLSX configuration layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/xlsx_export_config_panel/xlsx_export_config_panel.blp")]
    pub struct AkhXlsxExportConfigPanelContent {
        #[template_child]
        pub autofit_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub formatting_switch: TemplateChild<gtk::Switch>,
        #[template_child]
        pub data_types_switch: TemplateChild<gtk::Switch>,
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
}

impl AkhXlsxExportConfigPanel {
    /// Constructs a new XLSX export configuration panel with the recommended defaults.
    pub(crate) fn new() -> Self {
        let content = AkhXlsxExportConfigPanelContent::new();
        content.imp().autofit_switch.set_active(true);
        content.imp().formatting_switch.set_active(true);
        content.imp().data_types_switch.set_active(true);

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
    /// The panel currently always reports `.xlsx`, but it still emits the
    /// suffix immediately and again whenever any workbook option changes.
    pub(crate) fn connect_suffix_changed<F: Fn(String) + 'static>(&self, callback: F) {
        self.suffix_changed_callbacks
            .borrow_mut()
            .push(Box::new(callback));
        self.emit_suffix_changed();
    }

    /// Emits the current suffix to every registered listener.
    pub(crate) fn emit_suffix_changed(&self) {
        for callback in self.suffix_changed_callbacks.borrow().iter() {
            callback(String::from(".xlsx"));
        }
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

    /// Installs listeners that re-emit the suffix whenever a workbook option changes.
    fn install_internal_handlers(&self) {
        let panel = self.clone();
        self.content
            .imp()
            .autofit_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .formatting_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
            });

        let panel = self.clone();
        self.content
            .imp()
            .data_types_switch
            .connect_active_notify(move |_| {
                panel.emit_suffix_changed();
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

        assert!(panel.autofit_enabled(), "Auto-fit should be enabled by default.");
        assert!(
            panel.formatting_enabled(),
            "Basic formatting should be enabled by default."
        );
        assert!(
            panel.data_types_enabled(),
            "Data types preservation should be enabled by default."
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
}
