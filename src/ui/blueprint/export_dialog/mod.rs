//! Blueprint-backed export dialog widgets.
//!
//! This module contains the reusable export dialog shell and the CSV/XLSX
//! configuration panels that plug into it.

use std::cell::{Cell, RefCell};
use std::fs::{self, OpenOptions};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk::{self, TemplateChild, glib, prelude::*, subclass::prelude::*};

use crate::app_settings::{ExportDialogSettings, resolve_export_dialog_initial_dir};
use crate::export::format::ExportFormat;
use crate::i18n::trc;

pub(crate) mod csv_export_config_panel;
pub(crate) mod pdf_export_config_panel;
pub(crate) mod progress_dialog;
pub(crate) mod xlsx_export_config_panel;

const DOCUMENT_CSV_BYTES: &[u8] = include_bytes!("../../../../assets/document_csv.png");
const DOCUMENT_XLSX_BYTES: &[u8] = include_bytes!("../../../../assets/document_xlsx.png");
const DOCUMENT_PDF_BYTES: &[u8] = include_bytes!("../../../../assets/document_pdf.png");
const MAX_EXPORT_FILENAME_BYTES: usize = 255;

/// Describes the severity used when rendering validation feedback inline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ValidationSeverity {
    /// Validation failed and the user must fix the input.
    Error,
    /// Validation passed, but the current target already exists.
    Warning,
}

/// Describes the resolved export target after the shell validates the current inputs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExportTargetValidationOutcome {
    /// The target is valid and ready to use.
    Valid(PathBuf),
    /// The target is valid, but the file already exists and should be treated as a warning.
    Warning(PathBuf, String),
    /// The target is invalid and the caller must fix the displayed message first.
    Invalid(String),
}

mod imp {
    use super::*;

    /// Private Blueprint-backed widget holding the export dialog shell layout.
    #[derive(Default, gtk::CompositeTemplate)]
    #[template(file = "src/ui/blueprint/export_dialog/export_dialog.blp")]
    pub struct AkhExportDialogContent {
        #[template_child]
        pub titlebar_action_box: TemplateChild<gtk::Box>,
        #[template_child]
        pub csv_format_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub csv_format_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub xlsx_format_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub xlsx_format_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub pdf_format_button: TemplateChild<gtk::ToggleButton>,
        #[template_child]
        pub pdf_format_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub info_title_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub info_icon_image: TemplateChild<gtk::Image>,
        #[template_child]
        pub info_description_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub config_content: TemplateChild<gtk::Box>,
        #[template_child]
        pub dialog_body: TemplateChild<gtk::Box>,
        #[template_child]
        pub filename_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub folder_entry: TemplateChild<gtk::Entry>,
        #[template_child]
        pub validation_error_label: TemplateChild<gtk::Label>,
        #[template_child]
        pub reveal_check_button: TemplateChild<gtk::CheckButton>,
        #[template_child]
        pub browse_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub export_spinner: TemplateChild<gtk::Spinner>,
        #[template_child]
        pub export_button: TemplateChild<gtk::Button>,
        #[template_child]
        pub cancel_button: TemplateChild<gtk::Button>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for AkhExportDialogContent {
        const NAME: &'static str = "AkhExportDialogContent";
        type Type = super::AkhExportDialogContent;
        type ParentType = gtk::Window;

        fn class_init(klass: &mut Self::Class) {
            klass.bind_template();
        }

        fn instance_init(obj: &glib::subclass::InitializingObject<Self>) {
            obj.init_template();
            let widget = unsafe { obj.as_ref() };
            let imp = widget.imp();
            imp.xlsx_format_button
                .set_group(Some(&*imp.csv_format_button));
            imp.pdf_format_button
                .set_group(Some(&*imp.csv_format_button));
        }
    }

    impl ObjectImpl for AkhExportDialogContent {
        fn dispose(&self) {
            let window = self.obj();
            window.set_titlebar(Option::<&gtk::Widget>::None);
            while let Some(child) = window.first_child() {
                child.unparent();
            }
        }
    }
    impl WidgetImpl for AkhExportDialogContent {}
    impl WindowImpl for AkhExportDialogContent {}
}

glib::wrapper! {
    /// Blueprint-backed content widget for the export dialog shell.
    pub struct AkhExportDialogContent(ObjectSubclass<imp::AkhExportDialogContent>)
        @extends gtk::Widget, gtk::Window,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget, gtk::Native, gtk::Root, gtk::ShortcutManager;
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

    /// Returns the titlebar action container that hosts the Reveal and Export controls.
    pub(crate) fn titlebar_action_box(&self) -> &gtk::Box {
        &self.imp().titlebar_action_box
    }

    /// Returns the CSV format selector icon image.
    pub(crate) fn csv_format_icon_image(&self) -> &gtk::Image {
        &self.imp().csv_format_icon_image
    }

    /// Returns the XLSX format button.
    pub(crate) fn pdf_format_button(&self) -> &gtk::ToggleButton {
        &self.imp().pdf_format_button
    }

    /// Returns the PDF format selector icon image.
    pub(crate) fn pdf_format_icon_image(&self) -> &gtk::Image {
        &self.imp().pdf_format_icon_image
    }

    /// Returns the XLSX format toggle.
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

    /// Returns the main dialog body container.
    pub(crate) fn dialog_body(&self) -> &gtk::Box {
        &self.imp().dialog_body
    }

    /// Returns the filename entry.
    pub(crate) fn filename_entry(&self) -> &gtk::Entry {
        &self.imp().filename_entry
    }

    /// Returns the folder entry.
    pub(crate) fn folder_entry(&self) -> &gtk::Entry {
        &self.imp().folder_entry
    }

    /// Returns the shared validation message label.
    pub(crate) fn validation_error_label(&self) -> &gtk::Label {
        &self.imp().validation_error_label
    }

    /// Returns the reveal checkbox.
    pub(crate) fn reveal_check_button(&self) -> &gtk::CheckButton {
        &self.imp().reveal_check_button
    }

    /// Sets whether the reveal checkbox is active.
    pub(crate) fn set_reveal_enabled(&self, enabled: bool) {
        self.reveal_check_button().set_active(enabled);
    }

    /// Returns the browse button.
    pub(crate) fn browse_button(&self) -> &gtk::Button {
        &self.imp().browse_button
    }

    /// Returns the spinner shown inside the export button while work is in flight.
    pub(crate) fn export_spinner(&self) -> &gtk::Spinner {
        &self.imp().export_spinner
    }

    /// Returns the export button.
    pub(crate) fn export_button(&self) -> &gtk::Button {
        &self.imp().export_button
    }

    /// Enables or disables the export button.
    pub(crate) fn set_export_button_enabled(&self, enabled: bool) {
        self.export_button().set_sensitive(enabled);
    }

    /// Returns whether the exported file should be revealed after a successful export.
    pub(crate) fn is_reveal_enabled(&self) -> bool {
        self.reveal_check_button().is_active()
    }

    /// Switches the export action between idle and busy states.
    pub(crate) fn set_export_busy_state(&self, busy: bool) {
        self.dialog_body().set_sensitive(!busy);
        self.titlebar_action_box().set_sensitive(!busy);
        self.export_button().set_sensitive(!busy);
        // Like Escape, Cancel waits until the export is done.
        self.imp().cancel_button.set_sensitive(!busy);

        if busy {
            self.export_spinner().set_visible(true);
            self.export_spinner().start();
        } else {
            self.export_spinner().stop();
            self.export_spinner().set_visible(false);
        }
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

    /// Updates the shared validation label and toggles its severity styling.
    pub(crate) fn set_validation_message(
        &self,
        message: Option<&str>,
        severity: ValidationSeverity,
    ) {
        set_validation_message(self.validation_error_label(), message, severity);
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
            ExportFormat::Pdf => {
                self.info_title_label().set_text("About PDF Export");
                self.info_description_label().set_text(
                    "PDF writes the report's page layout as printable pages. Choose which page sets to include and, for each, all pages or a selection such as 1, 3, 5-10.",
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

    /// Sets the PDF selector artwork.
    pub(crate) fn set_pdf_format_icon_texture(&self, texture: Option<&gtk::gdk::Texture>) {
        self.pdf_format_icon_image().set_paintable(texture);
    }

    /// Sets the info card artwork.
    pub(crate) fn set_info_icon_texture(&self, texture: Option<&gtk::gdk::Texture>) {
        self.info_icon_image().set_paintable(texture);
    }

    /// Requests a layout recalculation for the shell.
    pub(crate) fn queue_resize_to_content(&self) {
        let window = self.clone();
        glib::idle_add_local_once(move || {
            window.set_default_size(-1, -1);
            window.queue_resize();
        });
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

/// Builds the folder-only chooser used by the export dialog Browse button.
pub(crate) fn build_export_folder_chooser_dialog<W: IsA<gtk::Window>>(
    parent: &W,
    initial_folder: Option<&Path>,
) -> gtk::FileChooserDialog {
    let chooser = gtk::FileChooserDialog::builder()
        .title(trc("export.folder_dialog.title", "Select Export Folder"))
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::SelectFolder)
        .build();
    chooser.add_button(
        &trc("export.folder_dialog.cancel", "Cancel"),
        gtk::ResponseType::Cancel,
    );
    chooser.add_button(
        &trc("export.folder_dialog.select", "Select"),
        gtk::ResponseType::Accept,
    );
    chooser.set_default_response(gtk::ResponseType::Accept);

    if let Some(folder) = initial_folder {
        let current = gtk::gio::File::for_path(folder);
        // Navigate into the export folder. Selecting it as a file instead opens
        // its parent while GTK asynchronously loads the folder listing.
        if let Err(error) = chooser.set_current_folder(Some(&current)) {
            eprintln!("Unable to set export folder chooser folder: {error}");
        }
    }

    chooser
}

/// Applies the selected export folder to the shell and refreshes validation.
pub(crate) fn apply_export_folder_selection(dialog: &AkhExportDialog, selected_folder: &Path) {
    dialog
        .content()
        .set_folder_text(selected_folder.display().to_string());
    let _ = dialog.refresh_export_validation_state();
}

/// The public wrapper that owns the export dialog window.
#[derive(Clone)]
pub(crate) struct AkhExportDialog {
    window: gtk::Window,
    content: AkhExportDialogContent,
    csv_panel: csv_export_config_panel::AkhCsvExportConfigPanel,
    xlsx_panel: xlsx_export_config_panel::AkhXlsxExportConfigPanel,
    pdf_panel: pdf_export_config_panel::AkhPdfExportConfigPanel,
    csv_artwork: gtk::gdk::Texture,
    xlsx_artwork: gtk::gdk::Texture,
    pdf_artwork: gtk::gdk::Texture,
    export_settings: Rc<RefCell<ExportDialogSettings>>,
    /// The dialog that says what the export is doing, while one is.
    progress: Rc<RefCell<Option<progress_dialog::ProgressDialog>>>,
    /// How to stop the export that is going on, when it can be stopped.
    export_cancel: Rc<RefCell<Option<crate::export::progress::ExportCancel>>>,
    busy: Rc<Cell<bool>>,
    export_path_valid: Rc<Cell<bool>>,
    options_valid: Rc<Cell<bool>>,
}

impl AkhExportDialog {
    /// Constructs a new export dialog shell.
    pub(crate) fn new() -> Self {
        let content = AkhExportDialogContent::new();
        let window: gtk::Window = content.clone().upcast();
        window.set_application(Some(&relm4::main_application()));
        window.set_title(Some("Export Options"));
        window.set_default_width(960);
        window.set_default_height(760);
        window.set_deletable(true);
        window.set_resizable(false);

        let csv_panel = csv_export_config_panel::AkhCsvExportConfigPanel::new();
        let xlsx_panel = xlsx_export_config_panel::AkhXlsxExportConfigPanel::new();
        let pdf_panel = pdf_export_config_panel::AkhPdfExportConfigPanel::new();
        let csv_artwork = load_export_texture(DOCUMENT_CSV_BYTES);
        let xlsx_artwork = load_export_texture(DOCUMENT_XLSX_BYTES);
        let pdf_artwork = load_export_texture(DOCUMENT_PDF_BYTES);
        let export_settings = Rc::new(RefCell::new(ExportDialogSettings::default()));

        content.set_csv_format_icon_texture(Some(&csv_artwork));
        content.set_xlsx_format_icon_texture(Some(&xlsx_artwork));
        content.set_pdf_format_icon_texture(Some(&pdf_artwork));

        content.set_config_panel(csv_panel.widget());
        content.csv_format_button().set_active(true);
        content.set_format_info(ExportFormat::Csv);
        content.set_info_icon_texture(Some(&csv_artwork));

        let dialog = Self {
            window,
            content,
            csv_panel,
            xlsx_panel,
            pdf_panel,
            csv_artwork,
            xlsx_artwork,
            pdf_artwork,
            export_settings,
            progress: Rc::new(RefCell::new(None)),
            export_cancel: Rc::new(RefCell::new(None)),
            busy: Rc::new(Cell::new(false)),
            export_path_valid: Rc::new(Cell::new(false)),
            options_valid: Rc::new(Cell::new(false)),
        };
        dialog.install_state_handlers();
        dialog.install_validity_handlers();
        dialog.install_suffix_handlers();
        dialog.install_format_handlers();
        dialog.install_pdf_format_handler();
        dialog.install_escape_to_close();
        dialog.options_valid.set(dialog.csv_panel.is_valid());
        dialog.sync_export_button_state();
        dialog
    }

    /// Replaces the in-memory export-dialog settings draft and synchronizes the shell.
    pub(crate) fn set_export_dialog_settings(&self, settings: &ExportDialogSettings) {
        *self.export_settings.borrow_mut() = settings.clone();
        self.export_path_valid.set(false);
        self.options_valid.set(false);

        let resolved_dir = resolve_export_dialog_initial_dir(settings.last_export_dir.as_deref());
        if let Some(dir) = resolved_dir {
            self.content.set_folder_text(dir.display().to_string());
        } else {
            self.content.set_folder_text("");
        }

        self.content.set_reveal_enabled(settings.reveal_enabled);
        self.csv_panel.set_settings(&settings.csv_panel);
        self.xlsx_panel.set_settings(&settings.xlsx_panel);

        match settings.last_format {
            ExportFormat::Csv => self.content.csv_format_button().set_active(true),
            ExportFormat::Xlsx => self.content.xlsx_format_button().set_active(true),
            ExportFormat::Pdf => self.content.pdf_format_button().set_active(true),
        }

        if self.is_csv_format_active() {
            self.csv_panel.emit_validity_changed();
        } else if self.is_pdf_format_active() {
            self.pdf_panel.emit_validity_changed();
        } else {
            self.xlsx_panel.emit_validity_changed();
        }
        self.refresh_filename_suffix();
        self.refresh_export_validation_state();
        self.sync_export_button_state();
    }

    /// Returns a snapshot of the current in-memory export-dialog settings draft.
    pub(crate) fn export_dialog_settings(&self) -> ExportDialogSettings {
        self.export_settings.borrow().clone()
    }

    /// Revalidates the current folder and filename entries and updates the inline feedback.
    pub(crate) fn refresh_export_validation_state(&self) -> ExportTargetValidationOutcome {
        self.export_path_valid.set(false);
        let folder_text = self.content.folder_text();
        let filename_text = self.content.filename_text();

        let folder_error = validate_output_folder(&folder_text);
        let filename_error = validate_output_filename(&filename_text);
        let outcome = if let Some(folder_error) = folder_error {
            self.content
                .set_validation_message(Some(&folder_error), ValidationSeverity::Error);
            ExportTargetValidationOutcome::Invalid(folder_error)
        } else if let Some(filename_error) = filename_error {
            self.content
                .set_validation_message(Some(&filename_error), ValidationSeverity::Error);
            ExportTargetValidationOutcome::Invalid(filename_error)
        } else {
            let folder = Path::new(folder_text.trim());
            match validate_export_target(folder, &filename_text) {
                ExportTargetValidationOutcome::Valid(path) => {
                    self.content
                        .set_validation_message(None, ValidationSeverity::Error);
                    ExportTargetValidationOutcome::Valid(path)
                }
                ExportTargetValidationOutcome::Warning(path, message) => {
                    self.content
                        .set_validation_message(Some(&message), ValidationSeverity::Warning);
                    ExportTargetValidationOutcome::Warning(path, message)
                }
                ExportTargetValidationOutcome::Invalid(message) => {
                    self.content
                        .set_validation_message(Some(&message), ValidationSeverity::Error);
                    ExportTargetValidationOutcome::Invalid(message)
                }
            }
        };

        self.export_path_valid.set(matches!(
            outcome,
            ExportTargetValidationOutcome::Valid(_) | ExportTargetValidationOutcome::Warning(_, _)
        ));
        self.sync_export_button_state();
        self.content.queue_resize_to_content();
        outcome
    }

    /// Installs listeners that refresh the inline validation whenever the target changes.
    pub(crate) fn install_validation_handlers(&self) {
        let dialog = self.clone();
        self.content.filename_entry().connect_changed(move |_| {
            dialog.export_path_valid.set(false);
            dialog.refresh_export_validation_state();
        });

        let dialog = self.clone();
        self.content.folder_entry().connect_changed(move |_| {
            dialog.export_path_valid.set(false);
            dialog.refresh_export_validation_state();
        });
    }

    /// Installs listeners that keep the export button in sync with panel validity.
    fn install_validity_handlers(&self) {
        let dialog = self.clone();
        self.csv_panel.connect_validity_changed(move |is_valid| {
            dialog.options_valid.set(is_valid);
            dialog.sync_export_button_state();
            dialog.content.queue_resize_to_content();
        });

        let dialog = self.clone();
        self.xlsx_panel.connect_validity_changed(move |is_valid| {
            dialog.options_valid.set(is_valid);
            dialog.sync_export_button_state();
            dialog.content.queue_resize_to_content();
        });

        let dialog = self.clone();
        self.pdf_panel.connect_validity_changed(move |is_valid| {
            if dialog.is_pdf_format_active() {
                dialog.options_valid.set(is_valid);
                dialog.sync_export_button_state();
            }
        });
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

    /// Returns whether the shell currently considers the export path valid.
    pub(crate) fn export_path_valid(&self) -> bool {
        self.export_path_valid.get()
    }

    /// Returns whether the shell currently considers the active options valid.
    pub(crate) fn options_valid(&self) -> bool {
        self.options_valid.get()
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

    /// Returns the raw CSV export settings selected in the active panel.
    pub(crate) fn csv_options(&self) -> crate::app_settings::ExportPanelSettings {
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

    /// Returns whether the PDF format is currently selected.
    pub(crate) fn is_pdf_format_active(&self) -> bool {
        self.content.pdf_format_button().is_active()
    }

    /// Returns the PDF panel so callers can set the page count and read the selection.
    pub(crate) fn pdf_panel(&self) -> &pdf_export_config_panel::AkhPdfExportConfigPanel {
        &self.pdf_panel
    }

    /// Emits the active panel's suffix so the filename entry stays in sync.
    pub(crate) fn refresh_filename_suffix(&self) {
        if self.is_csv_format_active() {
            self.csv_panel.emit_suffix_changed();
        } else if self.is_pdf_format_active() {
            self.apply_pdf_suffix();
        } else {
            self.xlsx_panel.emit_suffix_changed();
        }
    }

    /// Points the filename entry at a `.pdf` extension.
    fn apply_pdf_suffix(&self) {
        let entry = self.content.filename_entry();
        let current = entry.text().to_string();
        let updated = replace_tail_extension(&current, ".pdf");
        if updated != current {
            entry.set_text(&updated);
        }
    }

    /// Sets the busy state used while export work is running.
    pub(crate) fn set_export_busy_state(&self, busy: bool) {
        self.busy.set(busy);
        self.window.set_deletable(!busy);
        self.content.set_export_busy_state(busy);
        self.sync_export_button_state();
        // An export that takes a while gets a dialog that says what it is doing; one that is over by then does not.
        if let Some(previous) = self.progress.borrow_mut().take() {
            previous.dismiss();
        }
        if busy {
            let cancel = self.export_cancel.borrow().clone();
            let progress = progress_dialog::ProgressDialog::new("Exporting", cancel.is_some());
            if let Some(cancel) = cancel {
                let progress_for_cancel = progress.clone();
                progress.connect_cancel(move || {
                    cancel.cancel();
                    progress_for_cancel.set_cancelling();
                });
            }
            progress.present_after_delay(&self.window, progress_dialog::SHOW_AFTER_MS);
            *self.progress.borrow_mut() = Some(progress);
        } else {
            *self.export_cancel.borrow_mut() = None;
        }
    }

    /// Takes the progress dialog away, for an export that is over and whose window is about to close.
    pub(crate) fn dismiss_progress(&self) {
        if let Some(progress) = self.progress.borrow_mut().take() {
            progress.dismiss();
        }
    }

    /// Lets the export that is about to begin be stopped from its progress dialog.
    pub(crate) fn set_export_cancel(&self, cancel: Option<crate::export::progress::ExportCancel>) {
        *self.export_cancel.borrow_mut() = cancel;
    }

    /// Says what the export is doing, in the progress dialog.
    pub(crate) fn set_export_status(&self, status: &crate::export::progress::ExportStatus) {
        if let Some(progress) = self.progress.borrow().as_ref() {
            progress.set_status(status);
        }
    }

    /// The dialog that says what the export is doing.
    #[cfg(test)]
    pub(crate) fn progress_dialog(&self) -> Option<progress_dialog::ProgressDialog> {
        self.progress.borrow().clone()
    }

    /// Opens the export folder chooser and applies the selection if accepted.
    pub(crate) fn show_export_folder_chooser(&self, parent: &gtk::ApplicationWindow) {
        let initial_folder = selected_folder_from_entry(self.content.folder_text());
        let chooser = build_export_folder_chooser_dialog(parent, initial_folder.as_deref());
        let dialog = self.clone();
        chooser.connect_response(move |chooser, response| {
            if response == gtk::ResponseType::Accept
                && let Some(file) = chooser.file()
                && let Some(path) = file.path()
            {
                apply_export_folder_selection(&dialog, &path);
            }
            chooser.close();
        });
        chooser.present();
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

    /// Installs listeners that keep the in-memory draft synchronized with the shell.
    fn install_state_handlers(&self) {
        let export_settings = self.export_settings.clone();
        let dialog = self.clone();
        self.content.folder_entry().connect_changed(move |entry| {
            export_settings.borrow_mut().last_export_dir =
                selected_folder_from_entry(entry.text().to_string())
                    .map(|path| path.display().to_string());
            dialog.refresh_export_validation_state();
        });

        let export_settings = self.export_settings.clone();
        self.content
            .reveal_check_button()
            .connect_active_notify(move |button| {
                export_settings.borrow_mut().reveal_enabled = button.is_active();
            });

        let export_settings = self.export_settings.clone();
        let dialog = self.clone();
        self.csv_panel
            .connect_settings_changed(move |panel_settings| {
                export_settings.borrow_mut().csv_panel = panel_settings;
                if dialog.is_csv_format_active() {
                    dialog.refresh_filename_suffix();
                    dialog.options_valid.set(dialog.csv_panel.is_valid());
                    dialog.sync_export_button_state();
                }
                dialog.content.queue_resize_to_content();
            });

        let export_settings = self.export_settings.clone();
        let dialog = self.clone();
        self.xlsx_panel
            .connect_settings_changed(move |panel_settings| {
                export_settings.borrow_mut().xlsx_panel = panel_settings;
                if dialog.is_xlsx_format_active() {
                    dialog.refresh_filename_suffix();
                    dialog.options_valid.set(dialog.xlsx_panel.is_valid());
                    dialog.sync_export_button_state();
                }
                dialog.content.queue_resize_to_content();
            });
    }

    /// Installs listeners that swap the visible panel and info card.
    fn install_format_handlers(&self) {
        let content = self.content.clone();
        let csv_panel = self.csv_panel.clone();
        let export_settings = self.export_settings.clone();
        let artwork = self.csv_artwork.clone();
        let csv_dialog = self.clone();
        self.content
            .csv_format_button()
            .connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }

                export_settings.borrow_mut().last_format = ExportFormat::Csv;
                csv_dialog.options_valid.set(false);
                content.set_config_panel(csv_panel.widget());
                content.set_format_info(ExportFormat::Csv);
                content.set_info_icon_texture(Some(&artwork));
                csv_panel.emit_validity_changed();
                csv_panel.emit_suffix_changed();
                content.queue_resize_to_content();
                csv_dialog.sync_export_button_state();
            });

        let content = self.content.clone();
        let xlsx_panel = self.xlsx_panel.clone();
        let export_settings = self.export_settings.clone();
        let artwork = self.xlsx_artwork.clone();
        let xlsx_dialog = self.clone();
        self.content
            .xlsx_format_button()
            .connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }

                export_settings.borrow_mut().last_format = ExportFormat::Xlsx;
                xlsx_dialog.options_valid.set(false);
                content.set_config_panel(xlsx_panel.widget());
                content.set_format_info(ExportFormat::Xlsx);
                content.set_info_icon_texture(Some(&artwork));
                xlsx_panel.emit_validity_changed();
                xlsx_panel.emit_suffix_changed();
                content.queue_resize_to_content();
                xlsx_dialog.sync_export_button_state();
            });
    }

    /// Closes the dialog when Escape is pressed, unless an export is under way.
    ///
    /// A control that uses Escape itself, such as an open popup, handles it first.
    fn install_escape_to_close(&self) {
        let key_controller = gtk::EventControllerKey::new();
        let (window, busy) = (self.window.clone(), self.busy.clone());
        key_controller.connect_key_pressed(move |_, key, _, _| {
            if key == gtk::gdk::Key::Escape && !busy.get() {
                window.close();
                return glib::Propagation::Stop;
            }
            glib::Propagation::Proceed
        });
        self.window.add_controller(key_controller);

        // The Cancel button in the header does what Escape does.
        let window = self.window.clone();
        self.content.imp().cancel_button.connect_clicked(move |_| window.close());
    }

    /// Installs the PDF toggle that swaps in its panel and info card.
    fn install_pdf_format_handler(&self) {
        let dialog = self.clone();
        self.content
            .pdf_format_button()
            .connect_toggled(move |button| {
                if !button.is_active() {
                    return;
                }
                dialog.export_settings.borrow_mut().last_format = ExportFormat::Pdf;
                dialog.options_valid.set(dialog.pdf_panel.is_valid());
                dialog.content.set_config_panel(dialog.pdf_panel.widget());
                dialog.content.set_format_info(ExportFormat::Pdf);
                dialog.content.set_info_icon_texture(Some(&dialog.pdf_artwork));
                dialog.apply_pdf_suffix();
                dialog.content.queue_resize_to_content();
                dialog.sync_export_button_state();
            });
    }

    /// Applies the combined export-button sensitivity rules.
    fn sync_export_button_state(&self) {
        let enabled = !self.busy.get() && self.export_path_valid.get() && self.options_valid.get();
        self.content.set_export_button_enabled(enabled);
    }
}

/// Loads a bundled PNG image into a GTK texture for display in the export dialog.
fn load_export_texture(bytes: &'static [u8]) -> gtk::gdk::Texture {
    gtk::gdk::Texture::from_bytes(&glib::Bytes::from_static(bytes))
        .expect("bundled export artwork should decode into a GTK texture")
}

/// Updates a validation label and applies the requested severity styling.
fn set_validation_message(label: &gtk::Label, message: Option<&str>, severity: ValidationSeverity) {
    label.remove_css_class("error");
    label.remove_css_class("warning");

    if let Some(message) = message {
        label.set_text(message);
        label.add_css_class(match severity {
            ValidationSeverity::Error => "error",
            ValidationSeverity::Warning => "warning",
        });
        label.set_visible(true);
    } else {
        label.set_text("");
        label.set_visible(false);
    }
}

/// Validates the selected folder text and returns the first problem, if any.
fn validate_output_folder(folder_text: &str) -> Option<String> {
    let trimmed = folder_text.trim();
    if trimmed.is_empty() {
        return Some(String::from("Select an export folder."));
    }

    let folder = Path::new(trimmed);
    if !folder.is_absolute() {
        return Some(String::from(
            "The selected export folder must be an absolute path.",
        ));
    }

    if !folder.exists() || !folder.is_dir() {
        return Some(String::from("The selected export folder does not exist."));
    }

    if !folder_is_writable(folder) {
        return Some(String::from(
            "You do not have permission to write to the selected export folder.",
        ));
    }

    None
}

/// Validates the filename text and returns the first problem, if any.
fn validate_output_filename(filename_text: &str) -> Option<String> {
    if filename_has_invalid_host_characters(filename_text) {
        return Some(String::from(
            "The output filename is invalid for this operating system.",
        ));
    }

    let trimmed = filename_text.trim();
    if trimmed.is_empty() {
        return Some(String::from("Enter an output filename."));
    }

    if trimmed.as_bytes().len() > MAX_EXPORT_FILENAME_BYTES {
        return Some(String::from("The output filename is too long."));
    }

    None
}

/// Validates the resolved export target once folder and filename validation have passed.
pub(crate) fn validate_export_target(
    folder: &Path,
    filename_text: &str,
) -> ExportTargetValidationOutcome {
    let path = folder.join(filename_text.trim());

    if path.exists() {
        ExportTargetValidationOutcome::Warning(path, String::from("This file already exists."))
    } else {
        ExportTargetValidationOutcome::Valid(path)
    }
}

/// Returns whether the filename contains characters the host OS cannot accept.
fn filename_has_invalid_host_characters(filename_text: &str) -> bool {
    filename_text.chars().any(|character| {
        matches!(
            character,
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
        )
    })
}

/// Returns whether the process can create and remove a file in the folder.
fn folder_is_writable(folder: &Path) -> bool {
    let probe_name = format!(
        ".akhsia-export-permission-check-{}.tmp",
        uuid::Uuid::new_v4()
    );
    let probe_path = folder.join(probe_name);

    match OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&probe_path)
    {
        Ok(file) => {
            drop(file);
            let _ = fs::remove_file(&probe_path);
            true
        }
        Err(_) => false,
    }
}

/// Reads the selected folder text from the entry, ignoring empty strings.
fn selected_folder_from_entry(folder_text: String) -> Option<PathBuf> {
    let trimmed = folder_text.trim();
    let path = Path::new(trimmed);
    if trimmed.is_empty() || !path.is_absolute() {
        None
    } else {
        Some(PathBuf::from(path))
    }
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
    use std::fs::{self, File};
    use std::path::PathBuf;
    use std::rc::Rc;

    use super::*;

    /// Runs the main loop for a while, so timers can fire.
    fn pump(milliseconds: u64) {
        let context = glib::MainContext::default();
        let until = std::time::Instant::now() + std::time::Duration::from_millis(milliseconds);
        while std::time::Instant::now() < until {
            while context.iteration(false) {}
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    #[gtk::test]
    fn the_progress_dialog_is_shown_only_for_an_export_that_goes_on_past_the_delay() {
        use crate::export::progress::ExportStatus;
        let dialog = AkhExportDialog::new();
        // A long export: nothing at first, then the dialog with what the export said last.
        dialog.set_export_busy_state(true);
        dialog.set_export_status(&ExportStatus { lines: vec![String::from("Total progress: 2 of 13 pages"), String::from("Line charts: 1 of 1 page")] });
        pump(progress_dialog::SHOW_AFTER_MS / 2);
        assert!(!dialog.progress_dialog().unwrap().is_presented(), "not yet");
        pump(progress_dialog::SHOW_AFTER_MS);
        let shown = dialog.progress_dialog().unwrap();
        assert!(shown.is_presented(), "the export is still going on");
        assert_eq!(shown.lines(), ["Total progress: 2 of 13 pages", "Line charts: 1 of 1 page"]);
        // It follows what the export says.
        dialog.set_export_status(&ExportStatus::line("Writing row 5 of 10…"));
        assert_eq!(shown.lines(), ["Writing row 5 of 10…"]);
        // And goes away when it is over.
        dialog.set_export_busy_state(false);
        assert!(!shown.is_presented());
        assert!(dialog.progress_dialog().is_none());

        // A quick export is over before the delay and never shows the dialog.
        dialog.set_export_busy_state(true);
        let quick = dialog.progress_dialog().unwrap();
        pump(100);
        dialog.set_export_busy_state(false);
        pump(progress_dialog::SHOW_AFTER_MS + 300);
        assert!(!quick.is_presented());

        // The timer of an export that is over does not show a dialog for the next one early.
        dialog.set_export_busy_state(true);
        let first = dialog.progress_dialog().unwrap();
        pump(progress_dialog::SHOW_AFTER_MS - 200);
        dialog.set_export_busy_state(false);
        dialog.set_export_busy_state(true);
        pump(300);
        assert!(!first.is_presented());
        assert!(!dialog.progress_dialog().unwrap().is_presented(), "the new export has not been going on long enough");
        dialog.set_export_busy_state(false);
    }

    #[gtk::test]
    fn an_export_that_can_be_stopped_has_a_close_button_that_stops_it_and_one_that_cannot_has_none() {
        use crate::export::progress::ExportCancel;
        let dialog = AkhExportDialog::new();
        let cancel = ExportCancel::new();
        dialog.set_export_cancel(Some(cancel.clone()));
        dialog.set_export_busy_state(true);
        let stoppable = dialog.progress_dialog().unwrap();
        assert!(stoppable.has_close_button());
        assert_eq!(stoppable.title(), "Exporting");
        assert!(!cancel.is_cancelled());
        stoppable.click_close();
        assert!(cancel.is_cancelled(), "the close button tells the export to stop");
        assert_eq!(stoppable.title(), "Cancelling…", "and says that it is stopping");
        dialog.set_export_busy_state(false);

        // The next export is not stopped by the last one's token, and a CSV export has nothing to stop.
        dialog.set_export_busy_state(true);
        assert!(!dialog.progress_dialog().unwrap().has_close_button());
        dialog.set_export_busy_state(false);
    }

    /// Creates a unique temporary export directory for validation tests.
    fn create_temp_export_dir() -> PathBuf {
        let path =
            std::env::temp_dir().join(format!("akhsia-export-dialog-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&path).expect("validation tests should be able to create temp dirs.");
        path
    }

    /// Removes a temporary export directory created by a validation test.
    fn remove_temp_export_dir(path: &PathBuf) {
        let _ = fs::remove_dir_all(path);
    }

    /// Returns a stable identity for the image's current paintable when one exists.
    fn image_paintable_ptr(image: &gtk::Image) -> Option<usize> {
        image
            .paintable()
            .map(|paintable| paintable.as_ptr() as usize)
    }

    /// Returns the button label for a specific dialog response.
    fn dialog_button_label(dialog: &gtk::FileChooserDialog, response: gtk::ResponseType) -> String {
        dialog
            .widget_for_response(response)
            .and_then(|widget| widget.downcast::<gtk::Button>().ok())
            .and_then(|button| button.label())
            .map(|label| label.to_string())
            .expect("chooser dialog should expose a labeled button for the requested response.")
    }

    /// Flushes the GTK main context so queued idle callbacks can run in tests.
    fn flush_main_context() {
        let main_context = glib::MainContext::default();
        for _ in 0..8 {
            while main_context.pending() {
                main_context.iteration(false);
            }
        }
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
        assert!(
            !dialog.window().is_resizable(),
            "The export dialog should not advertise native maximize or resize controls."
        );
        assert!(
            dialog.window().titlebar().is_some(),
            "The export dialog should attach a custom titlebar to the window."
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
            dialog
                .content()
                .csv_format_icon_image()
                .paintable()
                .is_some(),
            "The CSV selector icon should use the bundled artwork."
        );
        assert!(
            dialog
                .content()
                .xlsx_format_icon_image()
                .paintable()
                .is_some(),
            "The XLSX selector icon should use the bundled artwork."
        );
        assert!(
            dialog.content().pdf_format_icon_image().paintable().is_some(),
            "The PDF selector icon should use the bundled artwork like CSV and XLSX."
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
                    child.as_ptr()
                        == dialog
                            .csv_panel()
                            .widget()
                            .upcast_ref::<gtk::Widget>()
                            .as_ptr()
                })
                .unwrap_or(false),
            "The CSV panel should be hosted in the placeholder by default."
        );
    }

    /// Verifies the dialog restores the selected format, reveal state, and saved folder.
    #[gtk::test]
    fn akh_export_dialog_restores_persisted_export_dialog_settings() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();
        let mut settings = ExportDialogSettings::default();
        settings.last_format = ExportFormat::Xlsx;
        settings.reveal_enabled = false;
        settings.last_export_dir = Some(temp_dir.display().to_string());

        dialog.set_export_dialog_settings(&settings);

        assert!(
            dialog.is_xlsx_format_active(),
            "The dialog should restore the last selected export format."
        );
        assert!(
            !dialog.content().reveal_check_button().is_active(),
            "The dialog should restore the reveal checkbox state."
        );
        assert_eq!(
            dialog.content().folder_text(),
            temp_dir.display().to_string(),
            "The dialog should restore the saved export folder when it still exists."
        );
        assert_eq!(
            dialog.export_dialog_settings().last_format,
            ExportFormat::Xlsx,
            "The in-memory export dialog settings snapshot should reflect the restored format."
        );

        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies the dialog falls back to a safe folder when the saved export folder is gone.
    #[gtk::test]
    fn akh_export_dialog_falls_back_when_the_saved_export_folder_is_missing() {
        let missing_dir = std::env::temp_dir().join(format!(
            "akhsia-missing-export-folder-{}",
            uuid::Uuid::new_v4()
        ));
        let dialog = AkhExportDialog::new();
        let mut settings = ExportDialogSettings::default();
        settings.last_export_dir = Some(missing_dir.display().to_string());

        dialog.set_export_dialog_settings(&settings);

        assert_ne!(
            dialog.content().folder_text(),
            missing_dir.display().to_string(),
            "The export dialog should not reopen on a folder that no longer exists."
        );
        assert!(
            Path::new(&dialog.content().folder_text()).is_dir(),
            "The export dialog should fall back to a real directory."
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
        dialog.window().set_default_size(840, 620);
        dialog.content().xlsx_format_button().set_active(true);
        flush_main_context();

        assert!(
            dialog.is_xlsx_format_active(),
            "The XLSX format should be selected after toggling the format selector."
        );
        assert_eq!(
            dialog.window().default_width(),
            -1,
            "The shell should reset the dialog width to natural sizing after the panel swap."
        );
        assert_eq!(
            dialog.window().default_height(),
            -1,
            "The shell should reset the dialog height to natural sizing after the panel swap."
        );
    }

    /// Verifies the dialog requests a resize when validation rows appear and disappear.
    #[gtk::test]
    fn akh_export_dialog_requests_a_resize_when_validation_rows_change_visibility() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();

        dialog.window().set_default_size(830, 610);
        dialog.content().set_folder_text("");
        dialog.content().set_filename_text("");
        let _ = dialog.refresh_export_validation_state();
        flush_main_context();

        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Select an export folder.",
            "The invalid folder state should still surface the expected error text."
        );
        assert_eq!(
            dialog.window().default_width(),
            -1,
            "Showing the validation row should reset the window width to natural sizing."
        );
        assert_eq!(
            dialog.window().default_height(),
            -1,
            "Showing the validation row should reset the window height to natural sizing."
        );

        dialog.window().set_default_size(820, 600);
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();
        flush_main_context();

        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "",
            "The validation label should clear once the inputs become valid."
        );
        assert_eq!(
            dialog.window().default_width(),
            -1,
            "Hiding the validation row should reset the window width to natural sizing."
        );
        assert_eq!(
            dialog.window().default_height(),
            -1,
            "Hiding the validation row should reset the window height to natural sizing."
        );

        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies the dialog requests a resize when either config panel changes its own controls.
    #[gtk::test]
    fn akh_export_dialog_requests_a_resize_when_config_controls_change() {
        let dialog = AkhExportDialog::new();

        dialog.window().set_default_size(860, 630);
        dialog
            .csv_panel()
            .content()
            .imp()
            .header_switch
            .set_active(!dialog.csv_panel().content().imp().header_switch.is_active());
        flush_main_context();

        assert_eq!(
            dialog.window().default_width(),
            -1,
            "Changing a CSV option should reset the window width to natural sizing."
        );
        assert_eq!(
            dialog.window().default_height(),
            -1,
            "Changing a CSV option should reset the window height to natural sizing."
        );

        dialog.window().set_default_size(870, 640);
        dialog.content().xlsx_format_button().set_active(true);
        flush_main_context();

        dialog.window().set_default_size(880, 650);
        dialog
            .xlsx_panel()
            .content()
            .imp()
            .autofit_switch
            .set_active(
                !dialog
                    .xlsx_panel()
                    .content()
                    .imp()
                    .autofit_switch
                    .is_active(),
            );
        flush_main_context();

        assert_eq!(
            dialog.window().default_width(),
            -1,
            "Changing an XLSX option should reset the window width to natural sizing."
        );
        assert_eq!(
            dialog.window().default_height(),
            -1,
            "Changing an XLSX option should reset the window height to natural sizing."
        );
    }

    /// Verifies the export button disables when the active panel reports an invalid state.
    #[gtk::test]
    fn akh_export_dialog_disables_export_when_the_active_panel_is_invalid() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();

        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();

        assert!(
            dialog.content().export_button().is_sensitive(),
            "The export button should be enabled when the target is valid and the active panel is valid."
        );
        assert!(
            dialog.export_path_valid(),
            "The shell should consider the export path valid once the folder and filename pass validation."
        );
        assert!(
            dialog.options_valid(),
            "The shell should consider the active options valid before the panel is edited."
        );

        dialog
            .csv_panel()
            .content()
            .imp()
            .delimiter_dropdown
            .set_selected(3);
        dialog
            .csv_panel()
            .content()
            .imp()
            .custom_delimiter_entry
            .set_text("");

        assert!(
            !dialog.content().export_button().is_sensitive(),
            "The export button should disable itself when the active CSV panel becomes invalid."
        );
        assert_eq!(
            dialog
                .csv_panel()
                .content()
                .imp()
                .custom_delimiter_error_label
                .text()
                .as_str(),
            "Enter a custom delimiter.",
            "The CSV panel's inline error should appear while the export button stays disabled."
        );

        dialog
            .csv_panel()
            .content()
            .imp()
            .custom_delimiter_entry
            .set_text(";");

        assert!(
            dialog.content().export_button().is_sensitive(),
            "The export button should re-enable once the CSV panel becomes valid again. path_valid={}, options_valid={}",
            dialog.export_path_valid(),
            dialog.options_valid()
        );
        assert!(
            dialog.options_valid(),
            "The shell should consider the CSV options valid once the custom delimiter is filled in."
        );

        dialog
            .csv_panel()
            .content()
            .imp()
            .header_switch
            .set_active(!dialog.csv_panel().content().imp().header_switch.is_active());

        assert!(
            dialog.content().export_button().is_sensitive(),
            "Changing a valid CSV option should not leave the export button disabled."
        );

        remove_temp_export_dir(&temp_dir);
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

    /// Verifies the folder chooser is configured for folder selection and keeps the initial folder.
    #[gtk::test]
    fn export_folder_chooser_dialog_uses_select_folder_action() {
        let parent = gtk::Window::builder().build();
        let temp_dir = create_temp_export_dir();

        let chooser = build_export_folder_chooser_dialog(&parent, Some(temp_dir.as_path()));
        chooser.present();
        let main_context = glib::MainContext::default();
        // Folder enumeration is asynchronous; wait for the requested directory
        // rather than assuming eight idle iterations finish the filesystem load.
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
        while std::time::Instant::now() < deadline {
            while main_context.pending() {
                main_context.iteration(false);
            }
            if chooser.current_folder().and_then(|folder| folder.path()).as_deref()
                == Some(temp_dir.as_path())
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(
            chooser.action(),
            gtk::FileChooserAction::SelectFolder,
            "The chooser should only allow folder selection."
        );
        assert_eq!(
            dialog_button_label(&chooser, gtk::ResponseType::Cancel),
            "Cancel",
            "The chooser should expose a Cancel button."
        );
        assert_eq!(
            dialog_button_label(&chooser, gtk::ResponseType::Accept),
            "Select",
            "The chooser should expose a Select button."
        );
        assert_eq!(
            chooser
                .file()
                .or_else(|| chooser.current_folder())
                .and_then(|folder| folder.path())
                .as_deref(),
            Some(temp_dir.as_path()),
            "The chooser should preselect the supplied folder."
        );

        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies folder selections update the shell and rerun validation.
    #[gtk::test]
    fn export_folder_selection_updates_the_shell_and_revalidates() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();

        dialog.content().set_folder_text("");
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Select an export folder.",
            "The folder row should show the missing-folder error before selection changes."
        );

        apply_export_folder_selection(&dialog, temp_dir.as_path());

        assert_eq!(
            dialog.content().folder_text(),
            temp_dir.display().to_string(),
            "The selected folder row should update immediately after the chooser confirms a folder."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "",
            "The folder validation row should clear after the folder becomes valid."
        );
        assert!(
            matches!(
                dialog.refresh_export_validation_state(),
                ExportTargetValidationOutcome::Valid(_)
            ),
            "The shell should rerun validation after the folder changes."
        );

        remove_temp_export_dir(&temp_dir);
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

    /// Verifies empty folder input shows the folder validation row.
    #[gtk::test]
    fn export_dialog_validation_rejects_missing_folder() {
        let dialog = AkhExportDialog::new();
        dialog.content().set_folder_text("");
        dialog.content().set_filename_text("report.csv");

        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Invalid(message) if message == "Select an export folder."),
            "An empty folder should produce the missing-folder error."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Select an export folder.",
            "The folder error label should show the expected guidance."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "The shared validation label should use error styling for folder failures."
        );
    }

    /// Verifies relative folder input is rejected before export target validation runs.
    #[gtk::test]
    fn export_dialog_validation_rejects_relative_folder() {
        let dialog = AkhExportDialog::new();
        dialog.content().set_folder_text("./");
        dialog.content().set_filename_text("report.csv");

        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Invalid(message) if message == "The selected export folder must be an absolute path."),
            "Relative folders should never be treated as valid export targets."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "The selected export folder must be an absolute path.",
            "The shared validation label should explain that only absolute folders are allowed."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "Relative folder validation failures should use error styling."
        );
    }

    /// Verifies an empty filename shows the filename validation row.
    #[gtk::test]
    fn export_dialog_validation_rejects_empty_filename() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("");

        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Invalid(message) if message == "Enter an output filename."),
            "An empty filename should produce the missing-filename error."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Enter an output filename.",
            "The filename error label should show the expected guidance."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "The shared validation label should use error styling for filename failures."
        );
        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies the folder validation detects unwritable targets.
    #[cfg(unix)]
    #[gtk::test]
    fn export_dialog_validation_rejects_unwritable_target() {
        use std::os::unix::fs::PermissionsExt;

        let temp_dir = create_temp_export_dir();
        let mut permissions = fs::metadata(&temp_dir)
            .expect("temp dir should exist.")
            .permissions();
        permissions.set_mode(0o555);
        fs::set_permissions(&temp_dir, permissions)
            .expect("validation test should be able to make the folder read-only.");

        let dialog = AkhExportDialog::new();
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");

        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Invalid(message) if message == "You do not have permission to write to the selected export folder."),
            "A read-only folder should produce the permission error."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "You do not have permission to write to the selected export folder.",
            "The folder error label should show the permission guidance."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "Folder permission failures should use error styling."
        );

        let mut restored_permissions = fs::metadata(&temp_dir)
            .expect("validation test should still be able to read the temp dir metadata.")
            .permissions();
        restored_permissions.set_mode(0o755);
        fs::set_permissions(&temp_dir, restored_permissions)
            .expect("validation test should restore the temp directory permissions.");
        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies existing files are reported as warnings only after the hard checks pass.
    #[gtk::test]
    fn export_dialog_validation_reports_existing_targets_as_warnings_only_after_folder_and_filename_checks_pass()
     {
        let temp_dir = create_temp_export_dir();
        let existing_file = temp_dir.join("report.csv");
        File::create(&existing_file)
            .expect("validation test should be able to create the existing target file.");

        let dialog = AkhExportDialog::new();
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");

        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Warning(_, message) if message == "This file already exists."),
            "Existing targets should be downgraded to a warning."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("warning"),
            "Existing-file feedback should use warning styling."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "This file already exists.",
            "The warning text should explain that the file already exists."
        );

        dialog.content().set_folder_text("");
        let outcome = dialog.refresh_export_validation_state();
        assert!(
            matches!(outcome, ExportTargetValidationOutcome::Invalid(message) if message == "Select an export folder."),
            "Folder validation should take precedence over the existing-file warning."
        );
        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Select an export folder.",
            "The shared validation label should switch from the warning to the folder error immediately."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "The shared validation label should use error styling once the folder error takes over."
        );
        assert!(
            !dialog
                .content()
                .validation_error_label()
                .has_css_class("warning"),
            "The warning styling should be cleared once the warning no longer applies."
        );
        remove_temp_export_dir(&temp_dir);
    }

    /// Verifies the shared validation label disappears again once the inputs become valid.
    #[gtk::test]
    fn export_dialog_validation_hides_the_shared_message_when_inputs_become_valid() {
        let temp_dir = create_temp_export_dir();
        let dialog = AkhExportDialog::new();

        dialog.content().set_folder_text("");
        dialog.content().set_filename_text("");
        let _ = dialog.refresh_export_validation_state();

        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "Select an export folder.",
            "The folder error should be present for the invalid initial state."
        );
        assert!(
            dialog
                .content()
                .validation_error_label()
                .has_css_class("error"),
            "The shared validation label should use error styling for the invalid initial state."
        );

        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();

        assert_eq!(
            dialog.content().validation_error_label().text().as_str(),
            "",
            "The folder validation row should clear again after the folder becomes valid."
        );
        assert!(
            !dialog.content().validation_error_label().get_visible(),
            "The shared validation label should hide again after the inputs become valid."
        );

        remove_temp_export_dir(&temp_dir);
    }
}
