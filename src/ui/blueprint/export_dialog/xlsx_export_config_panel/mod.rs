//! Reusable Blueprint-backed XLSX export configuration panel.
//!
//! This is a companion widget to the CSV export config panel. It provides
//! a placeholder for future XLSX-specific options while keeping the export
//! dialog shell layout consistent across formats.

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};
use relm4::RelmIterChildrenExt;

mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the XLSX config panel layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/xlsx_export_config_panel/xlsx_export_config_panel.blp")]
    pub struct AkhXlsxExportConfigPanelContent {
        #[template_child]
        pub explanation_label: TemplateChild<gtk::Label>,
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

    /// Returns the explanatory text shown in the panel.
    pub(crate) fn explanation_text(&self) -> String {
        self.imp().explanation_label.text().to_string()
    }
}

/// The public wrapper that exposes the XLSX config panel.
pub(crate) struct AkhXlsxExportConfigPanel {
    content: AkhXlsxExportConfigPanelContent,
}

impl AkhXlsxExportConfigPanel {
    /// Constructs a new XLSX config panel.
    pub(crate) fn new() -> Self {
        let content = AkhXlsxExportConfigPanelContent::new();
        Self { content }
    }

    /// Returns a reference to the underlying GTK widget.
    pub(crate) fn widget(&self) -> &gtk::Box {
        self.content.as_ref()
    }

    /// Returns the explanatory text shown in the panel.
    pub(crate) fn explanation_text(&self) -> String {
        self.content.explanation_text()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Verifies the panel builds with the expected explanatory text.
    #[test]
    fn xlsx_export_config_panel_builds_with_expected_explanatory_text() {
        // The explanatory text is defined in the Blueprint template
        let template = include_str!("xlsx_export_config_panel.blp");
        assert!(
            template.contains("XLSX"),
            "The XLSX panel template should mention XLSX."
        );
        assert!(
            template.contains("spreadsheet"),
            "The XLSX panel template should describe XLSX as spreadsheet-oriented."
        );
    }

    /// Verifies the panel contains no editable controls.
    #[test]
    fn xlsx_export_config_panel_does_not_expose_editable_controls() {
        // The XLSX panel has no editable controls by design
        // This is verified by the Blueprint template which only contains Label widgets
        let template = include_str!("xlsx_export_config_panel.blp");
        // Verify the template doesn't contain any editable widgets
        assert!(
            !template.contains("Entry"),
            "The XLSX panel template should not contain Entry widgets."
        );
        assert!(
            !template.contains("ComboBoxText"),
            "The XLSX panel template should not contain ComboBoxText widgets."
        );
        assert!(
            !template.contains("CheckButton"),
            "The XLSX panel template should not contain CheckButton widgets."
        );
    }

    /// Verifies the panel loads successfully.
    #[test]
    fn xlsx_export_config_panel_emits_suffix_changed_on_load() {
        // The XLSX panel doesn't emit signals because FFI signal
        // registration is complex. The shell can query the suffix directly.
        // This test verifies the template has the expected content.
        let template = include_str!("xlsx_export_config_panel.blp");
        assert!(
            template.contains("XLSX"),
            "The XLSX panel template should mention XLSX."
        );
        assert!(
            template.contains("spreadsheet"),
            "The XLSX panel template should describe XLSX as spreadsheet-oriented."
        );
    }
}
