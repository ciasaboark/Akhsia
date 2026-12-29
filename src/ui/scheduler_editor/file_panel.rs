//! File-owned settings panel; generic editor passes output envelopes in and receives them back.
use super::controls::{Choice, entry_row};
use crate::scheduler::{
    configuration::ScheduledExport,
    output::CollisionPolicy,
    outputs::{OutputDefinition, file::FileOptions},
};
use crate::state::ReportDefinition;
use adw::prelude::*;
use relm4::gtk::{self, glib};
use std::{cell::RefCell, path::PathBuf, rc::Rc};
/// Owns file-output controls, defaults, report identities, and validation.
pub(super) struct FilePanel {
    pub(super) view: gtk::Box,
    folder: adw::EntryRow,
    folder_error: gtk::Label,
    filename: adw::EntryRow,
    generated_filename: RefCell<Option<String>>,
    filename_error: gtk::Label,
    choice_errors: Vec<(Choice, gtk::Label)>,
    query_error: gtk::Label,
    page_error: gtk::Label,
    format: Choice,
    query: Choice,
    page: Choice,
    page_summary: adw::ActionRow,
    page_choices: RefCell<Vec<(String, gtk::CheckButton)>>,
    page_body: gtk::Box,
    delimiter: Choice,
    headers: gtk::CheckButton,
    collision: Choice,
    raw_values: adw::SwitchRow,
}
impl FilePanel {
    /// Builds the module panel from its versioned opaque options.
    pub(super) fn new(
        options: Option<&OutputDefinition>,
        window: &gtk::Window,
    ) -> Result<Rc<Self>, String> {
        let body = gtk::Box::new(gtk::Orientation::Vertical, 12);
        let format_heading = gtk::Label::new(Some("Export format"));
        format_heading.set_xalign(0.0);
        format_heading.add_css_class("heading");
        body.append(&format_heading);
        let format_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        format_card.set_widget_name("schedule-card");
        body.append(&format_card);
        let format = Choice::new(
            &format_card,
            "File Format",
            &[("xlsx", "Excel Workbook"), ("csv", "CSV"), ("pdf", "PDF")],
        );
        let query = Choice::new(&format_card, "CSV Query", &[]);
        let page = Choice::new(&format_card, "PDF Page Set", &[("all", "All page sets")]);
        let page_summary = adw::ActionRow::builder().title("Page sets").subtitle("Include all page sets").build();
        let gear = gtk::Button::from_icon_name("emblem-system-symbolic");
        gear.set_valign(gtk::Align::Center);
        page_summary.add_suffix(&gear);
        super::controls::append_row(&format_card, &page_summary);
        let (page_window, page_body) = super::options_window(window, "PDF Page Sets");
        gear.connect_clicked(move |_| page_window.present());
        let delimiter = Choice::new(
            &format_card,
            "CSV Separator",
            &[
                ("comma", "Comma"),
                ("tab", "Tab"),
                ("semicolon", "Semicolon"),
                ("pipe", "Pipe"),
            ],
        );
        let headers = gtk::CheckButton::new();
        headers.set_active(true);
        let headers_row = adw::ActionRow::builder().title("Include CSV column headers").build();
        headers_row.add_suffix(&headers);
        super::controls::append_row(&format_card, &headers_row);
        let path_heading = gtk::Label::new(Some("Export path"));
        path_heading.set_xalign(0.0);
        path_heading.add_css_class("heading");
        body.append(&path_heading);
        let path_card = gtk::Box::new(gtk::Orientation::Vertical, 8);
        path_card.set_widget_name("schedule-card");
        body.append(&path_card);
        let folder = entry_row(&path_card, "Export Folder (required)", "Choose an existing folder for exported files");
        let folder_error = field_error(&folder);
        folder.set_text(&default_export_folder().map(|path| path.to_string_lossy().into_owned()).unwrap_or_default());
        let folder_button = gtk::Button::from_icon_name("folder-open-symbolic");
        folder_button.set_tooltip_text(Some("Choose export folder"));
        folder_button.set_valign(gtk::Align::Center);
        folder.add_suffix(&folder_button);
        let filename = entry_row(&path_card, "Filename Template", "report-${date}-${time}.xlsx");
        let filename_error = field_error(&filename);
        let query_error = field_error(&query.row);
        let page_error = field_error(&page_summary);
        filename.set_text("report-${date}-${time}.xlsx");
        let help = gtk::Button::from_icon_name("help-about-symbolic");
        help.set_tooltip_text(Some("Filename template help"));
        filename.add_suffix(&help);
        let (help_window, help_body) = super::options_window(window, "Filename Templates");
        let explanation = gtk::Label::new(Some(
            "Choose a filename using these placeholders:\n\n${year}, ${month}, ${day} — scheduled date components\n${hour}, ${minute}, ${second} — scheduled time components\n${date} — scheduled date\n${time} — scheduled time\n${schema} — selected schema\n\nExample: sales-${date}.pdf\n\nEnter only a filename. Choose its folder separately; paths are not allowed."
        ));
        explanation.set_wrap(true);
        explanation.set_xalign(0.0);
        help_body.append(&explanation);
        help.connect_clicked(move |_| help_window.present());
        let collision = Choice::new(
            &path_card,
            "Existing File",
            &[
                ("suffix", "Add a numbered suffix"),
                ("skip", "Skip"),
                ("overwrite", "Overwrite"),
            ],
        );
        let raw_values = adw::SwitchRow::builder()
            .title("Export raw values")
            .subtitle("Write values exactly as returned instead of using application formatting")
            .active(false)
            .build();
        super::controls::append_row(&format_card, &raw_values);

        let choice_errors = [&format, &delimiter, &collision].into_iter().map(|choice| (choice.clone(), field_error(&choice.row))).collect();
        let panel = Rc::new(Self {
            view: body,
            folder,
            folder_error,
            generated_filename: RefCell::new(options.is_none().then(|| filename.text().to_string())),
            filename,
            filename_error,
            choice_errors,
            query_error,
            page_error,
            format,
            query,
            page,
            page_summary,
            page_choices: RefCell::new(Vec::new()),
            page_body,
            delimiter,
            headers,
            collision,
            raw_values,
        });
        folder_button.connect_clicked({
            let panel = Rc::downgrade(&panel);
            let window = window.downgrade();
            move |_| {
                let Some(window) = window.upgrade() else {
                    return;
                };
                let Some(panel) = panel.upgrade() else {
                    return;
                };
                glib::spawn_future_local(async move {
                    let dialog = gtk::FileDialog::builder().title("Export Folder").build();
                    let current = PathBuf::from(panel.folder.text().trim());
                    if let Some(folder) = crate::app_settings::openable_directory(&current).or_else(default_export_folder) {
                        dialog.set_initial_folder(Some(&gtk::gio::File::for_path(folder)));
                    }
                    if let Ok(file) = dialog
                        .select_folder_future(Some(&window))
                        .await
                    {
                        if let Some(path) = file.path() {
                            panel.folder.set_text(&path.to_string_lossy());
                        }
                    }
                });
            }
        });
        panel.format.connect_changed({
            let panel = Rc::downgrade(&panel);
            move |_| {
                if let Some(panel) = panel.upgrade() {
                    panel.export_controls(true);
                }
            }
        });
        panel.format.remove_all();
        panel.format.append(Some("xlsx"), "Excel Workbook");
        panel.format.append(Some("csv"), "CSV");
        panel.format.set_active(Some(0));
        if let Some(definition) = options {
            let options = definition.file_options()?;
            panel.raw_values.set_active(options.raw_values);
            panel.folder.set_text(&options.folder.to_string_lossy());
            panel.format.set_active_id(Some(match options.export {
                ScheduledExport::Csv { .. } => "csv",
                ScheduledExport::Pdf { .. } => "pdf",
                _ => "xlsx",
            }));
            panel.filename.set_text(&options.filename);
            panel.collision.set_active_id(Some(match options.collision {
                CollisionPolicy::Overwrite => "overwrite",
                CollisionPolicy::Skip => "skip",
                _ => "suffix",
            }));
        }
        panel.export_controls(false);
        panel.update_folder_validation();
        panel.folder.connect_changed({
            let panel = Rc::downgrade(&panel);
            move |_| {
                if let Some(panel) = panel.upgrade() {
                    panel.update_folder_validation();
                }
            }
        });
        Ok(panel)
    }
    /// Explains missing/invalid required input immediately rather than only disabling Save.
    fn update_folder_validation(&self) {
        let message = if self.folder.text().is_empty() {
            "Choose an export folder to save this schedule."
        } else if !PathBuf::from(self.folder.text().as_str()).is_dir() {
            "The export folder does not exist. Choose an existing folder."
        } else {
            ""
        };
        show_field_error(&self.folder_error, message);
        if message.is_empty() {
            self.folder.remove_css_class("error");
        } else {
            self.folder.add_css_class("error");
        }
    }
    /// Notifies the editor when a manually entered or browsed folder changes.
    pub(super) fn connect_folder_changed(&self, callback: impl Fn() + 'static) {
        let callback = Rc::new(callback);
        for entry in [&self.folder, &self.filename] {
            let callback = callback.clone();
            entry.connect_changed(move |_| callback());
        }
        for (_, button) in self.page_choices.borrow().iter() {
            let callback = callback.clone();
            button.connect_toggled(move |_| callback());
        }
        for choice in [&self.format, &self.query, &self.delimiter, &self.collision] {
            let callback = callback.clone();
            choice.connect_changed(move |_| callback());
        }
    }
    /// Marks every invalid file-output input and shows all actionable messages together.
    pub(super) fn validate_inputs(&self, report: &ReportDefinition) -> Result<(), String> {
        let mut errors = Vec::new();
        let folder_error = if self.folder.text().is_empty() { Some("Choose an export folder.".to_owned()) }
            else if !PathBuf::from(self.folder.text().as_str()).is_absolute() || !self.folder_valid() { Some("Choose an existing absolute export folder.".to_owned()) } else { None };
        let filename_error = crate::scheduler::output::expand_filename(&self.filename.text(), &crate::scheduler::output::FilenameContext { scheduled_at: crate::scheduler::manager::now(), schema: Some("schema") }).err();
        for (entry, label, error) in [(&self.folder, &self.folder_error, folder_error), (&self.filename, &self.filename_error, filename_error)] {
            show_field_error(label, error.as_deref().unwrap_or(""));
            if let Some(error) = error { entry.add_css_class("error"); entry.set_tooltip_text(Some(&error)); errors.push(error); }
            else { entry.remove_css_class("error"); entry.set_tooltip_text(None); }
        }
        for (index, (choice, label)) in self.choice_errors.iter().enumerate() {
            let active = index != 1 || self.format.active_id().as_deref() == Some("csv");
            let missing = active && choice.active_id().is_none();
            let message = if missing { match index { 0 => "Choose a file format.", 1 => "Choose a CSV separator.", _ => "Choose how to handle existing files." } } else { "" };
            show_field_error(label, message);
            if missing { choice.row.add_css_class("error"); errors.push(message.into()); }
            else { choice.row.remove_css_class("error"); }
        }
        let csv_invalid = self.format.active_id().as_deref() == Some("csv") && self.query.active_id().is_none();
        let pdf_invalid = self.format.active_id().as_deref() == Some("pdf") && !self.page_choices.borrow().iter().any(|(_, button)| button.is_active());
        for (widget, label, message) in [
            (self.query.row.upcast_ref::<gtk::Widget>(), &self.query_error, if csv_invalid { "Choose a query to export." } else { "" }),
            (self.page_summary.upcast_ref::<gtk::Widget>(), &self.page_error, if pdf_invalid { "Select at least one page set." } else { "" }),
        ] {
            show_field_error(label, message);
            if message.is_empty() { widget.remove_css_class("error"); }
            else { widget.add_css_class("error"); errors.push(message.into()); }
        }
        // Field validation already explains these errors; do not duplicate the
        // module's equivalent message under an unrelated input.
        if errors.is_empty() {
            if let Err(error) = self.values(report) { return Err(error); }
        }
        let message = errors.join("\n");

        if errors.is_empty() { Ok(()) } else { Err(message) }
    }
    /// Checks folder validity for the editor's live Save sensitivity.
    pub(super) fn folder_valid(&self) -> bool {
        !self.folder.text().is_empty() && PathBuf::from(self.folder.text().as_str()).is_dir()
    }
    /// Populates report identities and preserves valid page selections after replacement.
    pub(super) fn set_report(&self, report: &ReportDefinition) {
        let old_format = self.format.active_id();
        self.format.remove_all();
        self.format.append(Some("xlsx"), "Excel Workbook");
        self.format.append(Some("csv"), "CSV");
        if report.page_layout.as_ref().is_some_and(|layout| !layout.page_definitions.is_empty()) {
            self.format.append(Some("pdf"), "PDF");
        }
        if !self.format.set_active_id(old_format.as_deref()) { self.format.set_active(Some(0)); }
        if self.generated_filename.borrow().as_deref() == Some(self.filename.text().as_str()) {
            let extension = self.format.active_id().unwrap_or_else(|| "xlsx".into());
            let generated = default_report_filename(&report.title, &extension);
            self.filename.set_text(&generated);
            *self.generated_filename.borrow_mut() = Some(generated);
        }
        let old = self.page.active_id();
        self.query.remove_all();
        for (index, query) in report.queries_for_storage().iter().enumerate() {
            self.query.append(Some(&index.to_string()), &query.name);
        }
        self.query.set_active(Some(0));
        self.page.remove_all();
        self.page.append(Some("all"), "All page sets");
        if let Some(layout) = &report.page_layout {
            for page in &layout.page_definitions {
                self.page.append(Some(&page.id), &page.name);
            }
        }
        while let Some(child) = self.page_body.first_child() { self.page_body.remove(&child); }
        self.page_choices.borrow_mut().clear();
        if let Some(layout) = &report.page_layout {
            for page in &layout.page_definitions {
                let button = gtk::CheckButton::with_label(&page.name);
                button.set_active(true);
                self.page_body.append(&button);
                self.page_choices.borrow_mut().push((page.id.clone(), button));
            }
        }
        for (_, button) in self.page_choices.borrow().iter() {
            let choices = self.page_choices.borrow().clone();
            let summary = self.page_summary.clone();
            button.connect_toggled(move |_| update_page_summary(&summary, &choices));
        }
        if old.is_some() {
            self.page.set_active_id(old.as_deref());
        } else {
            self.page.set_active(Some(0));
        }
    }
    /// Restores report-dependent fields after populating their models.
    pub(super) fn restore(&self, definition: &OutputDefinition) -> Result<(), String> {
        self.restore_export_selection(&definition.file_options()?);
        Ok(())
    }
    /// Collects owned settings and validates before returning the opaque envelope.
    pub(super) fn values(&self, report: &ReportDefinition) -> Result<OutputDefinition, String> {
        let export = match self.format.active_id().as_deref() {
            Some("csv") => ScheduledExport::Csv {
                query_index: self
                    .query
                    .active_id()
                    .ok_or("Choose a CSV query")?
                    .parse()
                    .map_err(|_| "Invalid CSV query")?,
                delimiter: match self.delimiter.active_id().as_deref() {
                    Some("tab") => b'\t',
                    Some("semicolon") => b';',
                    Some("pipe") => b'|',
                    _ => b',',
                },
                include_headers: self.headers.is_active(),
            },
            Some("pdf") => {
                let id = self.page.active_id().ok_or("Choose a valid PDF page set")?;
                if report.page_layout.is_none() {
                    return Err("This report has no page layout for PDF export.".into());
                }
                ScheduledExport::Pdf {
                    page_set_id: None,
                    page_set_ids: {
                        let choices = self.page_choices.borrow();
                        let ids = choices.iter().filter(|(_, button)| button.is_active()).map(|(id, _)| id.clone()).collect::<Vec<_>>();
                        if ids.is_empty() { return Err("Select at least one page set.".into()); }
                        (ids.len() != choices.len()).then_some(ids)
                    },
                }
            }
            _ => ScheduledExport::Xlsx,
        };

        let options = FileOptions {
            raw_values: self.raw_values.is_active(),
            folder: PathBuf::from(self.folder.text().as_str()),
            filename: self.filename.text().to_string(),
            collision: match self.collision.active_id().as_deref() {
                Some("overwrite") => CollisionPolicy::Overwrite,
                Some("skip") => CollisionPolicy::Skip,
                _ => CollisionPolicy::NumberedSuffix,
            },
            export,
        };
        options.validate()?;
        if !options.folder.is_dir() {
            return Err("Choose an existing export folder.".into());
        }
        Ok(OutputDefinition::file(options))
    }
    /// Shows format-specific controls and updates conventional filename extensions on format changes.
    fn export_controls(&self, update_extension: bool) {
        let format = self.format.active_id();
        let format = format.as_deref().unwrap_or("xlsx");
        self.query.set_visible(format == "csv");
        self.delimiter.set_visible(format == "csv");
        self.page.set_visible(false);
        self.page_summary.set_visible(format == "pdf");
        self.headers.set_visible(format == "csv");
        if let Some(row) = self.headers.ancestor(adw::ActionRow::static_type()) { row.set_visible(format == "csv"); }
        if let Some(parent) = self.raw_values.parent() {
            self.raw_values.set_visible(format != "pdf");
        }
        if update_extension {
            let name = self.filename.text();
            if let Some((stem, extension)) = name.rsplit_once('.') {
                if ["csv", "xlsx", "pdf"].contains(&extension) {
                    let generated = self.generated_filename.borrow().as_deref() == Some(name.as_str());
                    let updated = format!("{stem}.{format}");
                    self.filename.set_text(&updated);
                    if generated { *self.generated_filename.borrow_mut() = Some(updated); }
                }
            }
        }
    }
    /// Restores choices only after the selected report has populated identity dropdowns.
    fn restore_export_selection(&self, configuration: &FileOptions) {
        match &configuration.export {
            ScheduledExport::Csv {
                query_index,
                delimiter,
                include_headers,
            } => {
                self.query.set_active_id(Some(&query_index.to_string()));
                self.delimiter.set_active_id(Some(match delimiter {
                    b'\t' => "tab",
                    b';' => "semicolon",
                    b'|' => "pipe",
                    _ => "comma",
                }));
                self.headers.set_active(*include_headers);
            }
            ScheduledExport::Pdf { page_set_id, page_set_ids } => {
                for (id, button) in self.page_choices.borrow().iter() {
                    button.set_active(page_set_ids.as_ref().map_or_else(|| page_set_id.as_ref().is_none_or(|selected| selected == id), |ids| ids.contains(id)));
                }
                update_page_summary(&self.page_summary, &self.page_choices.borrow());
                if !self
                    .page
                    .set_active_id(Some(page_set_id.as_deref().unwrap_or("all")))
                {
                    self.page.set_active(None);
                }
            }
            _ => (),
        }
    }
}

/// Summarizes selected page sets using escaped markup for report-provided names.
fn update_page_summary(row: &adw::ActionRow, choices: &[(String, gtk::CheckButton)]) {
    let selected = choices.iter().filter(|(_, button)| button.is_active()).collect::<Vec<_>>();
    row.set_subtitle(&if selected.len() == choices.len() { "Include all page sets".into() } else {
        format!("Include {}", selected.iter().map(|(_, button)| format!("<b>{}</b>", glib::markup_escape_text(&button.label().unwrap_or_default()))).collect::<Vec<_>>().join(", "))
    });
}

/// Chooses an existing Documents directory, then Home, leaving the input blank if neither exists.
fn default_export_folder() -> Option<PathBuf> {
    glib::user_special_dir(glib::UserDirectory::Documents).filter(|path| path.is_absolute() && path.is_dir())
        .or_else(|| { let home = glib::home_dir(); (home.is_absolute() && home.is_dir()).then_some(home) })
}
/// Places validation text immediately below its owning row inside the shared card.
fn field_error(owner: &impl IsA<gtk::ListBoxRow>) -> gtk::Label {
    let label = gtk::Label::builder().xalign(0.0).wrap(true).margin_start(12).margin_end(12).margin_top(6).margin_bottom(8).build();
    label.add_css_class("error");
    let row = gtk::ListBoxRow::builder().activatable(false).selectable(false).child(&label).visible(false).build();
    if let Some(list) = owner.as_ref().parent().and_then(|parent| parent.downcast::<gtk::ListBox>().ok()) {
        list.insert(&row, owner.as_ref().index() + 1);
    }
    label
}
/// Hides the whole validation row when the field becomes valid, without leaving empty spacing.
fn show_field_error(label: &gtk::Label, message: &str) {
    label.set_text(message);
    if let Some(row) = label.parent() { row.set_visible(!message.is_empty()); }
}

/// Reuses export sanitization, then bounds the generated stem without splitting Unicode characters.
fn default_report_filename(title: &str, extension: &str) -> String {
    let stem = crate::export::dialog::sanitize_export_filename_stem(title)
        .chars().filter(|character| !character.is_control() && *character != '$')
        .map(|character| if character.is_whitespace() { '_' } else { character })
        .take(30).collect::<String>();
    let stem = stem.trim_matches('.');
    let filename = format!("{stem}.{extension}");
    if stem.is_empty() || crate::scheduler::output::validate_filename(&filename).is_err() {
        format!("report.{extension}")
    } else { filename }
}

#[cfg(test)]
mod filename_tests {
    /// Generated names must stay portable and literal while leaving the format extension intact.
    #[test]
    fn report_titles_become_bounded_safe_filenames() {
        assert_eq!(super::default_report_filename("Sales / West: Q1?", "csv"), "Sales__West_Q1.csv");
        assert_eq!(super::default_report_filename("A".repeat(40).as_str(), "pdf"), format!("{}.pdf", "A".repeat(30)));
        assert_eq!(super::default_report_filename("<>:*?", "xlsx"), "report.xlsx");
        assert!(!super::default_report_filename("${date}", "csv").contains("${"));
    }
}
