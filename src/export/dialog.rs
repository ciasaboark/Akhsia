//! Export dialog coordination for the report export flow.
//!
//! This module bridges the export dialog shell with the app-level export
//! pipeline. The Blueprint-backed shell owns the interactive controls, while
//! this module translates the selected values into an `ExportRequest` and a
//! destination path for the rest of the application.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk::{self, prelude::*};

use super::csv::CsvExportOptions;
use super::format::ExportFormat;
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
    dialog.install_validation_handlers();
    let _ = dialog.refresh_export_validation_state();

    {
        let dialog = dialog.clone();
        let parent = parent.clone();
        let browse_button = dialog.content().browse_button().clone();
        browse_button.connect_clicked(move |_| {
            dialog.show_export_folder_chooser(&parent);
        });
    }

    {
        let cancel_dialog = dialog.clone();
        let export_dialog = dialog.clone();
        let parent = parent.clone();
        let on_accept = on_accept.clone();
        let continue_export = build_export_continuation(&export_dialog, &parent, on_accept.clone());

        dialog
            .content()
            .cancel_button()
            .connect_clicked(move |_| cancel_dialog.window().close());

        dialog
            .content()
            .export_button()
            .connect_clicked(move |_| {
                let target = export_dialog.refresh_export_validation_state();
                match target {
                    crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Valid(path) => {
                        continue_export(path);
                    }
                    crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Warning(
                        path,
                        _,
                    ) => {
                        let confirmed_path = path.clone();
                        show_export_overwrite_prompt(&parent, &path, {
                            let continue_export = continue_export.clone();
                            move || continue_export(confirmed_path.clone())
                        });
                    }
                    crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Invalid(_) => {
                        return;
                    }
                }
            });
    }
}

/// Builds the continuation that resolves the export request and hands it to the caller.
fn build_export_continuation(
    export_dialog: &AkhExportDialog,
    parent: &gtk::ApplicationWindow,
    on_accept: impl Fn(PathBuf, ExportRequest) + Clone + 'static,
) -> Rc<dyn Fn(PathBuf)> {
    let export_dialog = export_dialog.clone();
    let parent = parent.clone();
    let on_accept = on_accept.clone();

    Rc::new(move |path: PathBuf| {
        let request = match build_export_request(&export_dialog) {
            Ok(request) => request,
            Err(error) => {
                show_export_error(&parent, "Export Report", &error);
                return;
            }
        };

        export_dialog.window().close();
        on_accept(path, request);
    })
}

/// Shows the overwrite confirmation prompt for an existing export target.
fn show_export_overwrite_prompt(
    parent: &gtk::ApplicationWindow,
    target_path: &Path,
    on_confirm: impl Fn() + 'static,
) {
    build_export_overwrite_prompt(target_path, on_confirm).show_modal(parent);
}

/// Builds the overwrite confirmation prompt so tests can inspect the dialog directly.
fn build_export_overwrite_prompt(
    target_path: &Path,
    on_confirm: impl Fn() + 'static,
) -> crate::ui::blueprint::alert_dialog::AkhAlertDialog {
    let message = format!(
        "The file already exists:\n{}\n\nOverwrite it?",
        target_path.display()
    );

    crate::ui::blueprint::alert_dialog::AkhAlertDialog::new()
        .with_title("Overwrite Existing File")
        .with_message(message)
        .with_cancel_button("Cancel", || {})
        .with_primary_button_destructive("Overwrite", on_confirm)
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

#[cfg(test)]
mod tests {
    use std::cell::Cell;
    use std::rc::Rc;

    use super::*;

    /// Verifies the overwrite prompt only continues the export flow when Overwrite is chosen.
    #[gtk::test]
    fn export_overwrite_prompt_only_continues_when_overwrite_is_confirmed() {
        let target_path = PathBuf::from("/tmp/akhsia-export-report.csv");
        let overwrite_count = Rc::new(Cell::new(0));
        let dialog = build_export_overwrite_prompt(target_path.as_path(), {
            let overwrite_count = overwrite_count.clone();
            move || overwrite_count.set(overwrite_count.get() + 1)
        });

        let cancel_button = dialog
            .content()
            .cancel_button()
            .expect("The overwrite prompt should expose a cancel button.");
        let overwrite_button = dialog
            .content()
            .primary_button()
            .expect("The overwrite prompt should expose an overwrite button.");

        cancel_button.emit_clicked();
        assert_eq!(
            overwrite_count.get(),
            0,
            "Cancel should not continue the overwrite flow."
        );

        overwrite_button.emit_clicked();
        assert_eq!(
            overwrite_count.get(),
            1,
            "Overwrite should continue the export flow exactly once."
        );
    }
}
