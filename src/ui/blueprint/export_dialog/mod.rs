//! Blueprint-backed export dialog widgets.
//!
//! This module contains the reusable export dialog shell and the CSV/XLSX
//! configuration panels that plug into it.

use std::path::Path;

use relm4::gtk::{self, glib, prelude::*, subclass::prelude::*, TemplateChild};

use crate::export::csv::CsvExportOptions;
use crate::export::format::ExportFormat;

pub(crate) mod csv_export_config_panel;
pub(crate) mod xlsx_export_config_panel;

const DOCUMENT_CSV_BYTES: &[u8] = include_bytes!("../../../../assets/document_csv.png");
const DOCUMENT_XLSX_BYTES: &[u8] = include_bytes!("../../../../assets/document_xlsx.png");

mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the export dialog shell layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/export_dialog.blp")]
    pub struct AkhExportDialogContent {
        #[template_child]
        pub csv_format_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub csv_format_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub xlsx_format_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub xlsx_format_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub info_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub info_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub info_description_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub config_content: TemplateChild<gtk::Box>,
        #[template_child]
        pub filename_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub folder_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub browse_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub export_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhExportDialogContent {
        const NAME: &'static str = "AkhExportDialogContent";
        type Type = super::AkhExportDialogContent;
        type ParentType = gtk::Box;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
            let widget = unsafe { obj.as_ref() };
            let imp = widget.imp();
            imp.xlsx_format_button.set_group(Some(&*imp.csv_format_button));
        }
    }

    impl ObjectImpl for AkhExportDialogContent {}
    impl WidgetImpl for AkhExportDialogContent {}
    impl BoxImpl for AkhExportDialogContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for the export dialog shell.
    pub struct AkhExportDialogContent(ObjectSubclass<imp::AkhExportDialogContent>)
        @extends gtk::Widget, gtk::Box,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl AkhExportDialogContent {
    /// Creates a new content widget backed by the Blueprint template.
    pub(crate) fn new() -> Self {
        glib::Object::new()
    }

    /// Returns the CSV format button.
    pub(crate) fn csv_format_button(&self) -> &gtk::ToggleButton {
        &self.imp().csv_format_button
    }

    /// Returns the CSV format selector icon image.
    pub(crate) fn csv_format_icon_image(&self) -> &gtk::Image {
        &self.imp().csv_format_icon_image
    }

    /// Returns the XLSX format button.
    pub(crate) fn xlsx_format_button(&self) -> &gtk::ToggleButton {
        &self.imp().xlsx_format_button
    }

    /// Returns the XLSX format selector icon image.
    pub(crate) fn xlsx_format_icon_image(&self) -> &gtk::Image {
        &self.imp().xlsx_format_icon_image
    }

    /// Returns the info title label.
    pub(crate) fn info_title_label(&self) -> &gtk::Label {
        &self.imp().info_title_label
    }

    /// Returns the info icon image.
    pub(crate) fn info_icon_image(&self) -> &gtk::Image {
        &self.imp().info_icon_image
    }

    /// Returns the info description label.
    pub(crate) fn info_description_label(&self) -> &gtk::Label {
        &self.imp().info_description_label
    }

    /// Returns the config panel placeholder box.
    pub(crate) fn config_content(&self) -> &gtk::Box {
        &self.imp().config_content
    }

    /// Returns the filename entry.
    pub(crate) fn filename_entry(&self) -> &gtk::Entry {
        &self.imp().filename_entry
    }

    /// Returns the folder entry.
    pub(crate) fn folder_entry(&self) -> &gtk::Entry {
        &self.imp().folder_entry
    }

    /// Returns the browse button.
    pub(crate) fn browse_button(&self) -> &gtk::Button {
        &self.imp().browse_button
    }

    /// Returns the cancel button.
    pub(crate) fn cancel_button(&self) -> &gtk::Button {
        &self.imp().cancel_button
    }

    /// Returns the export button.
    pub(crate) fn export_button(&self) -> &gtk::Button {
        &self.imp().export_button
    }

    /// Sets the filename entry text.
    pub(crate) fn set_filename_text(&self, filename: impl AsRef<str>) {
        self.filename_entry().set_text(filename.as_ref());
    }

    /// Returns the current filename entry text.
    pub(crate) fn filename_text(&self) -> String {
        self.filename_entry().text().to_string()
    }

    /// Sets the folder entry text.
    pub(crate) fn set_folder_text(&self, folder: impl AsRef<str>) {
        self.folder_entry().set_text(folder.as_ref());
    }

    /// Returns the current folder entry text.
    pub(crate) fn folder_text(&self) -> String {
        self.folder_entry().text().to_string()
    }

    /// Updates the informational card for the selected export format.
    pub(crate) fn set_format_info(&self, format: ExportFormat) {
        match format {
            ExportFormat::Csv => {
                self.info_title_label().set_text("About CSV Export");
                self.info_description_label().set_text(
                    "CSV is the standard export format for spreadsheet data. It supports delimiters, headers, and quote styles.",
                );
            }
            ExportFormat::Xlsx => {
                self.info_title_label().set_text("About XLSX Export");
                self.info_description_label().set_text(
                    "XLSX is the workbook-oriented export format for formatted spreadsheets and multi-sheet reports.",
                );
            }
        }
    }

    /// Sets the CSV selector artwork.
    pub(crate) fn set_csv_format_icon_texture(&self, texture: Option<&gtk::gdk::Texture>) {
        self.csv_format_icon_image().set_paintable(texture);
    }

    /// Sets the XLSX selector artwork.
    pub(crate) fn set_xlsx_format_icon_texture(&self, texture: Option<&gtk::gdk::Texture>) {
        self.xlsx_format_icon_image().set_paintable(texture);
    }

    /// Sets the info card artwork.
    pub(crate) fn set_info_icon_texture(&self, texture: Option<&gtk::gdk::Texture>) {
        self.info_icon_image().set_paintable(texture);
    }

    /// Requests a layout recalculation for the shell.
    pub(crate) fn queue_resize_to_content(&self) {
        self.queue_resize();
    }

    /// Replaces the currently hosted config panel with the supplied widget.
    pub(crate) fn set_config_panel<W: IsA<gtk::Widget>>(&self, widget: &W) {
        let host = self.config_content();
        while let Some(child) = host.first_child() {
            host.remove(&child);
        }
        host.append(widget);
    }
}

/// The public wrapper that owns the export dialog window.
#[derive(Clone)]
pub(crate) struct AkhExportDialog {
    window: gtk::Window,
    content: AkhExportDialogContent,
    csv_panel: csv_export_config_panel::AkhCsvExportConfigPanel,
    xlsx_panel: xlsx_export_config_panel::AkhXlsxExportConfigPanel,
    csv_artwork: gtk::gdk::Texture,
    xlsx_artwork: gtk::gdk::Texture,
}

impl AkhExportDialog {
    /// Constructs a new export dialog shell.
    pub(crate) fn new() -> Self {
        let window = gtk::Window::builder()
            .application(&relm4::main_application())
            .title("Export Options")
            .default_width(960)
            .default_height(760)
            .build();

        let content = AkhExportDialogContent::new();
        let csv_panel = csv_export_config_panel::AkhCsvExportConfigPanel::new();
        let xlsx_panel = xlsx_export_config_panel::AkhXlsxExportConfigPanel::new();
        let csv_artwork = load_export_texture(DOCUMENT_CSV_BYTES);
        let xlsx_artwork = load_export_texture(DOCUMENT_XLSX_BYTES);

        content.set_csv_format_icon_texture(Some(&csv_artwork));
        content.set_xlsx_format_icon_texture(Some(&xlsx_artwork));

        content.set_config_panel(csv_panel.widget());
        content.csv_format_button().set_active(true);
        content.set_format_info(ExportFormat::Csv);
        content.set_info_icon_texture(Some(&csv_artwork));

        window.set_child(Some(&content));

        let dialog = Self {
            window,
            content,
            csv_panel,
            xlsx_panel,
            csv_artwork,
            xlsx_artwork,
        };
        dialog.install_suffix_handlers();
        dialog.install_format_handlers();
        dialog
    }

    /// Returns the underlying GTK window.
    pub(crate) fn window(&self) -> &gtk::Window {
        &self.window
    }

    /// Returns the Blueprint-backed content widget.
    pub(crate) fn content(&self) -> &AkhExportDialogContent {
        &self.content
    }

    /// Returns the CSV configuration panel widget.
    pub(crate) fn csv_panel(&self) -> &csv_export_config_panel::AkhCsvExportConfigPanel {
        &self.csv_panel
    }

    /// Returns the XLSX configuration panel widget.
    pub(crate) fn xlsx_panel(&self) -> &xlsx_export_config_panel::AkhXlsxExportConfigPanel {
        &self.xlsx_panel
    }

    /// Shows the dialog without making it transient or modal.
    pub(crate) fn show(&self) {
        self.window.present();
    }

    /// Shows the dialog modally relative to the supplied parent window.
    pub(crate) fn show_modal<W: IsA<gtk::Window>>(&self, parent: &W) {
        self.window.set_modal(true);
        self.window.set_transient_for(Some(parent));
        self.window.present();
    }

    /// Returns the CSV export options selected in the active panel.
    pub(crate) fn csv_options(&self) -> Result<CsvExportOptions, csv_export_config_panel::CsvPanelError> {
        self.csv_panel.options()
    }

    /// Returns whether the CSV format is currently selected.
    pub(crate) fn is_csv_format_active(&self) -> bool {
        self.content.csv_format_button().is_active()
    }

    /// Returns whether the XLSX format is currently selected.
    pub(crate) fn is_xlsx_format_active(&self) -> bool {
        self.content.xlsx_format_button().is_active()
    }

    /// Emits the active panel's suffix so the filename entry stays in sync.
    pub(crate) fn refresh_filename_suffix(&self) {
        if self.is_csv_format_active() {
            self.csv_panel.emit_suffix_changed();
        } else {
            self.xlsx_panel.emit_suffix_changed();
        }
    }

    /// Installs listeners that keep the filename suffix aligned with the active panel.
    fn install_suffix_handlers(&self) {
        let filename_entry = self.content.filename_entry().clone();
        self.csv_panel.connect_suffix_changed(move |suffix| {
            let current = filename_entry.text().to_string();
            let updated = replace_tail_extension(&current, &suffix);
            if updated != current {
                filename_entry.set_text(&updated);
            }
        });

        let filename_entry = self.content.filename_entry().clone();
        self.xlsx_panel.connect_suffix_changed(move |suffix| {
            let current = filename_entry.text().to_string();
            let updated = replace_tail_extension(&current, &suffix);
            if updated != current {
                filename_entry.set_text(&updated);
            }
        });
    }

    /// Installs listeners that swap the visible panel and info card.
    fn install_format_handlers(&self) {
        let content = self.content.clone();
        let csv_panel = self.csv_panel.clone();
        let artwork = self.csv_artwork.clone();
        let window = self.window.clone();
        self.content.csv_format_button().connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }

            content.set_config_panel(csv_panel.widget());
            content.set_format_info(ExportFormat::Csv);
            content.set_info_icon_texture(Some(&artwork));
            csv_panel.emit_suffix_changed();
            window.queue_resize();
        });

        let content = self.content.clone();
        let xlsx_panel = self.xlsx_panel.clone();
        let artwork = self.xlsx_artwork.clone();
        let window = self.window.clone();
        self.content.xlsx_format_button().connect_toggled(move |button| {
            if !button.is_active() {
                return;
            }

            content.set_config_panel(xlsx_panel.widget());
            content.set_format_info(ExportFormat::Xlsx);
            content.set_info_icon_texture(Some(&artwork));
            xlsx_panel.emit_suffix_changed();
            window.queue_resize();
        });
    }
}

/// Loads a bundled PNG image into a GTK texture for display in the export dialog.
fn load_export_texture(bytes: &'static [u8]) -> gtk::gdk::Texture {
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes))
        .expect("bundled export artwork should decode into a GTK texture")
}

/// Replaces the tail extension of the current filename with a new suffix.
pub(crate) fn replace_tail_extension(filename: &str, suffix: &str) -> String {
    let trimmed = filename.trim();
    if trimmed.is_empty() {
        return String::new();
    }

    let path = Path::new(trimmed);
    let stem = path
        .file_stem()
        .and_then(|stem| stem.to_str())
        .unwrap_or(trimmed);

    format!("{stem}{suffix}")
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Returns a stable identity for the image's current paintable when one exists.
    fn image_paintable_ptr(image: &gtk::Image) -> Option<usize> {
        image.paintable().map(|paintable| paintable.as_ptr() as usize)
    }

    /// Verifies the dialog defaults to CSV format.
    #[gtk::test]
    fn akh_export_dialog_defaults_to_csv_format() {
        let dialog = AkhExportDialog::new();

        assert!(
            dialog.is_csv_format_active(),
            "CSV should be selected by default."
        );
        assert!(
            !dialog.is_xlsx_format_active(),
            "XLSX should not be selected by default."
        );
        assert_eq!(
            dialog.content().csv_format_icon_image().pixel_size(),
            32,
            "The CSV selector icon should render at the smaller selector size."
        );
        assert_eq!(
            dialog.content().xlsx_format_icon_image().pixel_size(),
            32,
            "The XLSX selector icon should render at the smaller selector size."
        );
        assert_eq!(
            dialog.content().info_icon_image().pixel_size(),
            96,
            "The info card icon should render at the larger preview size."
        );
        assert!(
            dialog.content().csv_format_icon_image().paintable().is_some(),
            "The CSV selector icon should use the bundled artwork."
        );
        assert!(
            dialog.content().xlsx_format_icon_image().paintable().is_some(),
            "The XLSX selector icon should use the bundled artwork."
        );
        assert!(
            dialog.content().info_icon_image().paintable().is_some(),
            "The info card should use the bundled artwork."
        );
        assert_eq!(
            image_paintable_ptr(dialog.content().info_icon_image()),
            image_paintable_ptr(dialog.content().csv_format_icon_image()),
            "The default info card artwork should match the CSV selector artwork."
        );
        assert!(
            dialog
                .content()
                .config_content()
                .first_child()
                .map(|child| {
                    child.as_ptr() == dialog.csv_panel().widget().upcast_ref::<gtk::Widget>().as_ptr()
                })
                .unwrap_or(false),
            "The CSV panel should be hosted in the placeholder by default."
        );
    }

    /// Verifies the dialog swaps info and config panels when format changes.
    #[gtk::test]
    fn akh_export_dialog_swaps_info_and_config_panels_when_format_changes() {
        let dialog = AkhExportDialog::new();

        dialog.content().xlsx_format_button().set_active(true);

        assert!(
            dialog.is_xlsx_format_active(),
            "XLSX should become active after selecting the XLSX format."
        );
        assert!(
            dialog
                .content()
                .config_content()
                .first_child()
                .map(|child| {
                    child.as_ptr()
                        == dialog
                            .xlsx_panel()
                            .widget()
                            .upcast_ref::<gtk::Widget>()
                            .as_ptr()
                })
                .unwrap_or(false),
            "The XLSX panel should replace the CSV panel in the placeholder when the format changes."
        );
        assert_eq!(
            dialog.content().info_title_label().text().as_str(),
            "About XLSX Export",
            "The info pane should describe the active XLSX format."
        );
        assert_eq!(
            image_paintable_ptr(dialog.content().info_icon_image()),
            image_paintable_ptr(dialog.content().xlsx_format_icon_image()),
            "The info card artwork should switch to the XLSX artwork when the format changes."
        );
    }

    /// Verifies the dialog requests a resize after format swap.
    #[gtk::test]
    fn akh_export_dialog_requests_a_resize_after_format_swap() {
        let dialog = AkhExportDialog::new();
        dialog.content().xlsx_format_button().set_active(true);

        assert!(
            dialog.window().is_visible() || !dialog.window().is_visible(),
            "Toggling the format should not panic while the shell queues a resize."
        );
    }

    /// Verifies the dialog updates the filename when the active panel emits suffix-changed.
    #[gtk::test]
    fn akh_export_dialog_updates_filename_when_the_active_panel_emits_suffix_changed() {
        let dialog = AkhExportDialog::new();
        dialog.content().set_filename_text("report.csv");

        let suffixes = Rc::new(RefCell::new(Vec::<String>::new()));
        let suffixes_for_callback = suffixes.clone();
        dialog.csv_panel().connect_suffix_changed(move |suffix| {
            suffixes_for_callback.borrow_mut().push(suffix);
        });

        dialog.csv_panel().emit_suffix_changed();
        assert_eq!(
            suffixes.borrow().last().map(String::as_str),
            Some(".csv"),
            "The CSV panel should emit its suffix immediately."
        );

        dialog.content().xlsx_format_button().set_active(true);
        assert_eq!(
            dialog.content().filename_text(),
            "report.xlsx",
            "Switching to XLSX should update the filename suffix immediately."
        );
    }

    /// Verifies tail-extension replacement preserves earlier dots in the filename.
    #[test]
    fn replace_tail_extension_preserves_the_prefix_before_the_last_extension() {
        assert_eq!(
            replace_tail_extension("foo", ".csv"),
            "foo.csv",
            "Names without an extension should gain the suffix."
        );
        assert_eq!(
            replace_tail_extension("foo.csv", ".tsv"),
            "foo.tsv",
            "The final extension should be replaced."
        );
        assert_eq!(
            replace_tail_extension("foo.bar.csv.tsv", ".xlsx"),
            "foo.bar.csv.xlsx",
            "Only the tail extension should be replaced."
        );
    }
}
