//! Export dialog coordination for the report export flow.
//!
//! This module bridges the export dialog shell with the app-level export
//! pipeline. The Blueprint-backed shell owns the interactive controls, while
//! this module translates the selected values into an `ExportRequest` and a
//! destination path for the rest of the application.

use std::path::{Path, PathBuf};

use relm4::gtk::{self, gio, prelude::*};

use super::csv::CsvExportOptions;
use super::format::ExportFormat;
use crate::i18n::trc;
use crate::ui::blueprint::error_dialog::AkhErrorDialog;
use crate::ui::blueprint::export_dialog::{replace_tail_extension, AkhExportDialog};

/// Captures the export format and format-specific options selected by the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExportRequest {
    /// Export the active query tab as a delimiter-separated text file.
    Csv { options: CsvExportOptions },
    /// Export every loaded query result as a multi-sheet Excel workbook.
    Xlsx,
}

impl ExportRequest {
    /// Returns the file format selected by the request.
    pub(crate) fn format(&self) -> ExportFormat {
        match self {
            Self::Csv { .. } => ExportFormat::Csv,
            Self::Xlsx => ExportFormat::Xlsx,
        }
    }

    /// Returns the extension suggested by the selected format/options.
    pub(crate) fn suggested_extension(&self) -> &'static str {
        match self {
            Self::Xlsx => "xlsx",
            Self::Csv { options } => match options.delimiter {
                b'\t' => "tsv",
                b'|' => "psv",
                b',' => "csv",
                _ => "csv",
            },
        }
    }
}

/// Opens the export options window and returns the chosen path and request.
pub(crate) fn show_export_options_dialog(
    parent: &gtk::ApplicationWindow,
    report_title: &str,
    _is_multi_query_report: bool,
    initial_dir: Option<&Path>,
    on_accept: impl Fn(PathBuf, ExportRequest) + Clone + 'static,
) {
    let dialog = AkhExportDialog::new();
    dialog.show_modal(parent);

    if let Some(initial_dir) = initial_dir {
        dialog
            .content()
            .set_folder_text(initial_dir.display().to_string());
    }

    dialog
        .content()
        .set_filename_text(default_export_filename(report_title, "csv"));
    dialog.refresh_filename_suffix();

    {
        let dialog = dialog.clone();
        let parent = parent.clone();
        let browse_button = dialog.content().browse_button().clone();
        browse_button.connect_clicked(move |_| {
            show_export_folder_dialog(&parent, &dialog);
        });
    }

    {
        let cancel_dialog = dialog.clone();
        let export_dialog = dialog.clone();
        let parent = parent.clone();
        let on_accept = on_accept.clone();

        dialog
            .content()
            .cancel_button()
            .connect_clicked(move |_| cancel_dialog.window().close());

        dialog
            .content()
            .export_button()
            .connect_clicked(move |_| {
                let request = match build_export_request(&export_dialog) {
                    Ok(request) => request,
                    Err(error) => {
                        show_export_error(&parent, "Export Report", &error);
                        return;
                    }
                };

                let folder_text = export_dialog.content().folder_text();
                if folder_text.trim().is_empty() {
                    show_export_error(
                        &parent,
                        "Export Report",
                        "Select an output folder before exporting.",
                    );
                    return;
                }

                let filename = export_dialog.content().filename_text();
                if filename.trim().is_empty() {
                    show_export_error(
                        &parent,
                        "Export Report",
                        "Enter an output filename before exporting.",
                    );
                    return;
                }

                let path = PathBuf::from(folder_text).join(filename);
                export_dialog.window().close();
                on_accept(path, request);
            });
    }
}

/// Opens a folder chooser dialog for the export destination.
fn show_export_folder_dialog(parent: &gtk::ApplicationWindow, dialog: &AkhExportDialog) {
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

    if let Some(folder) = selected_folder_from_entry(dialog.content().folder_text()) {
        let current = gio::File::for_path(folder);
        if let Err(error) = chooser.set_current_folder(Some(&current)) {
            eprintln!("Unable to set export folder chooser folder: {error}");
        }
    }

    let folder_entry = dialog.content().folder_entry().clone();
    chooser.connect_response(move |chooser, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = chooser.file()
            && let Some(path) = file.path()
        {
            folder_entry.set_text(path.display().to_string().as_str());
        }
        chooser.close();
    });

    chooser.present();
}

/// Reads the selected folder text from the entry, ignoring empty strings.
fn selected_folder_from_entry(folder_text: String) -> Option<PathBuf> {
    let trimmed = folder_text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

/// Builds the export request represented by the current dialog contents.
fn build_export_request(dialog: &AkhExportDialog) -> Result<ExportRequest, String> {
    if dialog.is_csv_format_active() {
        return Ok(ExportRequest::Csv {
            options: dialog.csv_options().map_err(|error| match error {
                crate::ui::blueprint::export_dialog::csv_export_config_panel::CsvPanelError::EmptyCustomDelimiter => {
                    String::from("Select a custom delimiter before exporting.")
                }
                crate::ui::blueprint::export_dialog::csv_export_config_panel::CsvPanelError::InvalidCustomDelimiter(error) => error,
            })?,
        });
    }

    Ok(ExportRequest::Xlsx)
}

/// Shows a simple export error dialog and keeps the export window open.
fn show_export_error(parent: &gtk::ApplicationWindow, title: &str, message: &str) {
    AkhErrorDialog::new(message.to_string())
        .with_title(title.to_string())
        .show_modal(parent);
}

/// Returns the default filename used when the export dialog first opens.
fn default_export_filename(report_title: &str, suffix: &str) -> String {
    let stem = sanitize_export_filename_stem(report_title);
    if stem.is_empty() {
        format!("report.{suffix}")
    } else {
        format!("{stem}.{suffix}")
    }
}

/// Removes filename-unsafe characters from a report title.
fn sanitize_export_filename_stem(report_title: &str) -> String {
    report_title
        .chars()
        .filter(|character| {
            !matches!(
                character,
                '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' | '\0'
            )
        })
        .collect::<String>()
        .trim()
        .to_string()
}

/// Replaces the tail filename extension when the shell needs to normalize a path.
pub(crate) fn normalize_export_request_path(path: &Path, request: &ExportRequest) -> PathBuf {
    let suffix = format!(".{}", request.suggested_extension());
    let Some(file_name) = path.file_name().and_then(|name| name.to_str()) else {
        return path.with_extension(request.suggested_extension());
    };

    let updated_file_name = replace_tail_extension(file_name, &suffix);
    match path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.join(updated_file_name),
        _ => PathBuf::from(updated_file_name),
    }
}
