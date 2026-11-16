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
use std::{path::PathBuf, rc::Rc};
/// Owns file-output controls, defaults, report identities, and validation.
pub(super) struct FilePanel {
    pub(super) view: gtk::Box,
    folder: adw::EntryRow,
    filename: adw::EntryRow,
    format: Choice,
    query: Choice,
    page: Choice,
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
        let format = Choice::new(
            &body,
            "File Format",
            &[("xlsx", "Excel Workbook"), ("csv", "CSV"), ("pdf", "PDF")],
        );
        let query = Choice::new(&body, "CSV Query", &[]);
        let page = Choice::new(&body, "PDF Page Set", &[("all", "All page sets")]);
        let delimiter = Choice::new(
            &body,
            "CSV Separator",
            &[
                ("comma", "Comma"),
                ("tab", "Tab"),
                ("semicolon", "Semicolon"),
                ("pipe", "Pipe"),
            ],
        );
        let headers = gtk::CheckButton::with_label("Include CSV column headers");
        headers.set_active(true);
        body.append(&headers);
        let folder = entry_row(&body, "Export Folder", "Choose a folder");
        let folder_button = gtk::Button::with_label("Choose Export Folder…");
        body.append(&folder_button);
        let filename = entry_row(&body, "Filename Template", "report-${date}-${time}.xlsx");
        filename.set_text("report-${date}-${time}.xlsx");
        let tokens = gtk::Label::new(Some(
            "Tokens: ${year}, ${month}, ${day}, ${hour}, ${minute}, ${second}, ${date}, ${time}, ${schema}. Paths are not allowed.",
        ));
        tokens.set_wrap(true);
        tokens.set_xalign(0.0);
        body.append(&tokens);
        let collision = Choice::new(
            &body,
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
        super::controls::append_row(&body, &raw_values);

        let panel = Rc::new(Self {
            view: body,
            folder,
            filename,
            format,
            query,
            page,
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
                    if let Ok(file) = gtk::FileDialog::builder()
                        .title("Export Folder")
                        .build()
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
        Ok(panel)
    }
    /// Populates report identities and preserves valid page selections after replacement.
    pub(super) fn set_report(&self, report: &ReportDefinition) {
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
                    page_set_id: (id != "all").then(|| id.to_string()),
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
        self.page.set_visible(format == "pdf");
        self.headers.set_visible(format == "csv");
        if let Some(parent) = self.raw_values.parent() {
            parent.set_visible(format != "pdf");
        }
        if update_extension {
            let name = self.filename.text();
            if let Some((stem, extension)) = name.rsplit_once('.') {
                if ["csv", "xlsx", "pdf"].contains(&extension) {
                    self.filename.set_text(&format!("{stem}.{format}"));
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
            ScheduledExport::Pdf { page_set_id } => {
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
