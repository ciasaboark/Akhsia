//! Export dialog coordination for the report export flow.
//!
//! This module bridges the export dialog shell with the app-level export
//! pipeline. The Blueprint-backed shell owns the interactive controls, while
//! this module translates the selected values into an `ExportRequest` and a
//! destination path for the rest of the application.

use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::mpsc::{self, TryRecvError};

use relm4::gtk::{self, glib, prelude::*};
use adw::prelude::*;

use super::csv::CsvExportOptions;
use super::format::ExportFormat;
use super::progress::{CANCELLED_MESSAGE, ExportCancel, ExportEvent};
use crate::app_settings::ExportDialogSettings;
use crate::ui::blueprint::error_dialog::AkhErrorDialog;
use crate::ui::blueprint::export_dialog::{AkhExportDialog, replace_tail_extension};

/// Captures the export format and format-specific options selected by the user.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ExportRequest {
    /// Export the active query tab as a delimiter-separated text file.
    Csv { options: CsvExportOptions },
    /// Export every loaded query result as a multi-sheet Excel workbook.
    Xlsx {
        /// Whether to write the values exactly as returned instead of as the table shows them.
        raw_values: bool,
    },
    /// Write the page layout as a PDF; `pages` holds zero-based indexes, or all pages when `None`.
    Pdf { pages: Option<Vec<usize>> },
}

impl ExportRequest {
    /// Returns the file format selected by the request.
    pub(crate) fn format(&self) -> ExportFormat {
        match self {
            Self::Csv { .. } => ExportFormat::Csv,
            Self::Xlsx { .. } => ExportFormat::Xlsx,
            Self::Pdf { .. } => ExportFormat::Pdf,
        }
    }

    /// Returns the extension suggested by the selected format/options.
    pub(crate) fn suggested_extension(&self) -> &'static str {
        match self {
            Self::Xlsx { .. } => "xlsx",
            Self::Pdf { .. } => "pdf",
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
    pdf_pages: Option<Vec<crate::ui::workspace::page_layout::renderer::render_plan::PageSetPages>>,
    prefer_pdf: bool,
    export_settings: ExportDialogSettings,
    on_accept: impl Fn(PathBuf, ExportRequest, ExportDialogSettings, mpsc::Sender<ExportEvent>, ExportCancel)
    + Clone
    + 'static,
) {
    let dialog = AkhExportDialog::new();
    dialog
        .content()
        .set_filename_text(default_export_filename(report_title, "csv"));
    let pdf_page_count = pdf_pages.as_ref().map(|sets| sets.iter().map(|set| set.rows()).sum::<usize>());
    dialog.pdf_panel().set_page_sets(pdf_pages);
    dialog.set_export_dialog_settings(&export_settings);
    if pdf_page_count.is_some() && prefer_pdf {
        dialog.content().pdf_format_button().set_active(true);
    } else if pdf_page_count.is_none() && export_settings.last_format == ExportFormat::Pdf {
        dialog.content().csv_format_button().set_active(true);
    }
    dialog.show_modal(parent);
    // Put the focus ring on the format that is actually selected, not the first button.
    let content = dialog.content();
    let active_button = if dialog.is_pdf_format_active() {
        content.pdf_format_button()
    } else if dialog.is_xlsx_format_active() {
        content.xlsx_format_button()
    } else {
        content.csv_format_button()
    };
    active_button.grab_focus();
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
        let export_dialog = dialog.clone();
        let parent = parent.clone();
        let on_accept = on_accept.clone();
        let continue_export = build_export_continuation(&export_dialog, &parent, on_accept.clone());

        dialog.content().export_button().connect_clicked(move |_| {
            let target = export_dialog.refresh_export_validation_state();
            let export_settings = export_dialog.export_dialog_settings();
            match target {
                crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Valid(path) => {
                    continue_export(path, export_settings.clone());
                }
                crate::ui::blueprint::export_dialog::ExportTargetValidationOutcome::Warning(
                    path,
                    _,
                ) => {
                    let confirmed_path = path.clone();
                    show_export_overwrite_prompt(&export_dialog, &parent, &path, {
                        let continue_export = continue_export.clone();
                        let export_settings = export_settings.clone();
                        move || continue_export(confirmed_path.clone(), export_settings.clone())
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
    on_accept: impl Fn(PathBuf, ExportRequest, ExportDialogSettings, mpsc::Sender<ExportEvent>, ExportCancel)
    + Clone
    + 'static,
) -> Rc<dyn Fn(PathBuf, ExportDialogSettings)> {
    let export_dialog = export_dialog.clone();
    let parent = parent.clone();
    let on_accept = on_accept.clone();

    Rc::new(
        move |path: PathBuf, export_settings: ExportDialogSettings| {
            let request = match build_export_request(&export_settings, export_dialog.pdf_panel().selected_pages()) {
                Ok(request) => request,
                Err(error) => {
                    show_export_error(&parent, Path::new(&path), &error);
                    return;
                }
            };

            let normalized_path = normalize_export_request_path(&path, &request);
            let (result_sender, result_receiver) = mpsc::channel();
            let result_dialog = export_dialog.clone();
            let result_parent = parent.clone();
            // What the export says goes to the card, and when it is over the dialog says how it went.
            glib::timeout_add_local(std::time::Duration::from_millis(50), move || {
                loop {
                    let result = match result_receiver.try_recv() {
                        Ok(ExportEvent::Progress(status)) => {
                            result_dialog.set_export_status(&status);
                            continue;
                        }
                        Ok(ExportEvent::Finished(result)) => result,
                        Err(TryRecvError::Empty) => return glib::ControlFlow::Continue,
                        Err(TryRecvError::Disconnected) => {
                            crate::crash_reporting::report("export.worker_stopped", "disconnected");
                            Err(String::from("The export operation did not complete."))
                        }
                    };
                    handle_export_result(
                        &result_dialog,
                        &result_parent,
                        normalized_path.as_path(),
                        export_settings.reveal_enabled,
                        result,
                        |path| {
                            let _ = reveal_exported_file(path);
                        },
                    );
                    return glib::ControlFlow::Break;
                }
            });

            // Any export can be stopped from its progress dialog.
            let cancel = ExportCancel::new();
            export_dialog.set_export_cancel(Some(cancel.clone()));
            export_dialog.set_export_busy_state(true);
            on_accept(path, request, export_settings, result_sender, cancel);
        },
    )
}

/// Shows the overwrite confirmation prompt for an existing export target.
fn show_export_overwrite_prompt(
    export_dialog: &AkhExportDialog,
    fallback_parent: &gtk::ApplicationWindow,
    target_path: &Path,
    on_confirm: impl Fn() + 'static,
) {
    let primary_parent = export_dialog.window();
    let parent: &gtk::Window = if primary_parent.is_visible() {
        primary_parent
    } else {
        fallback_parent.as_ref()
    };

    let dialog = build_export_overwrite_prompt(target_path, on_confirm);
    dialog.set_transient_for(Some(parent));
    dialog.present();
}

/// Builds the overwrite confirmation prompt so tests can inspect the dialog directly.
#[allow(deprecated)] // MessageDialog retains the standalone-window presentation required here.
fn build_export_overwrite_prompt(
    target_path: &Path,
    on_confirm: impl Fn() + 'static,
) -> adw::MessageDialog {
    let filename = target_path.file_name().unwrap_or(target_path.as_os_str()).to_string_lossy();
    let message = format!(
        "A file named “{filename}” already exists. Replacing it will overwrite its contents."
    );
    let dialog = adw::MessageDialog::new(None::<&gtk::Window>, Some("Replace existing file?"), Some(&message));
    dialog.set_modal(true);
    dialog.add_responses(&[("cancel", "Cancel"), ("replace", "Replace")]);
    dialog.set_response_appearance("replace", adw::ResponseAppearance::Destructive);
    dialog.set_default_response(Some("cancel"));
    dialog.set_close_response("cancel");
    // Dismissal never overwrites, and repeated responses cannot resume an export twice.
    let resolved = std::cell::Cell::new(false);
    dialog.connect_response(None, move |_, response| {
        if !resolved.replace(true) && response == "replace" {
            on_confirm();
        }
    });
    dialog
}

/// Builds the export request represented by the current dialog contents.
fn build_export_request(
    export_settings: &ExportDialogSettings,
    pdf_pages: Option<Vec<usize>>,
) -> Result<ExportRequest, String> {
    if export_settings.last_format == ExportFormat::Pdf {
        return Ok(ExportRequest::Pdf { pages: pdf_pages });
    }
    if export_settings.last_format == ExportFormat::Csv {
        return Ok(ExportRequest::Csv {
            options: crate::ui::blueprint::export_dialog::csv_export_config_panel::AkhCsvExportConfigPanel::options_from_settings(
                &export_settings.csv_panel,
            )
            .map_err(|error| match error {
                crate::ui::blueprint::export_dialog::csv_export_config_panel::CsvPanelError::EmptyCustomDelimiter => {
                    String::from("Select a custom delimiter before exporting.")
                }
                crate::ui::blueprint::export_dialog::csv_export_config_panel::CsvPanelError::InvalidCustomDelimiter(error) => error,
            })?,
        });
    }

    Ok(ExportRequest::Xlsx {
        raw_values: crate::ui::blueprint::export_dialog::xlsx_export_config_panel::AkhXlsxExportConfigPanel::raw_values_from_settings(
            &export_settings.xlsx_panel,
        ),
    })
}

/// Handles the final export result from the application.
fn handle_export_result<W: IsA<gtk::Window>>(
    dialog: &AkhExportDialog,
    parent: &W,
    target_path: &Path,
    reveal_requested: bool,
    result: Result<(), String>,
    reveal_path: impl Fn(&Path),
) {
    match result {
        Ok(()) => {
            // The progress dialog is a window of its own, so it does not go with the export window.
            dialog.dismiss_progress();
            dialog.window().close();
            if reveal_requested {
                reveal_path(target_path);
            }
        }
        // An export the user stopped is not a failure: the dialog is as it was, ready for another go.
        Err(error) if error == CANCELLED_MESSAGE => dialog.set_export_busy_state(false),
        Err(error) => {
            dialog.set_export_busy_state(false);
            show_export_error(parent, target_path, &error);
        }
    }
}

/// Shows a simple export error dialog and keeps the export window open.
fn show_export_error<W: IsA<gtk::Window>>(parent: &W, target_path: &Path, error: &str) {
    build_export_failure_dialog(target_path, error).show_modal(parent);
}

/// Reveals the exported file in the platform file manager.
fn reveal_exported_file(target_path: &Path) -> Result<(), String> {
    showfile::show_path_in_file_manager(target_path);
    Ok(())
}

/// Builds the export failure dialog so tests can inspect the rendered message.
fn build_export_failure_dialog(target_path: &Path, error: &str) -> AkhErrorDialog {
    AkhErrorDialog::new(build_export_failure_message(target_path, error))
        .with_title("Export Report")
}

/// Formats the export failure message shown to the user.
fn build_export_failure_message(target_path: &Path, error: &str) -> String {
    if is_permission_denied_export_error(error) {
        format!(
            "File {} cannot be saved. You do not have sufficient permission to write to the selected location.",
            target_path.display()
        )
    } else {
        error.to_string()
    }
}

/// Returns true when an export error looks like a permissions failure.
fn is_permission_denied_export_error(error: &str) -> bool {
    let lower = error.to_ascii_lowercase();
    lower.contains("permission denied")
        || lower.contains("access is denied")
        || lower.contains("operation not permitted")
        || lower.contains("os error 13")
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
pub(crate) fn sanitize_export_filename_stem(report_title: &str) -> String {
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
    use std::cell::RefCell;
    use std::rc::Rc;

    use super::*;

    /// Default and close responses must cancel. Only explicit replacement may resume export;
    /// separate dialog instances model each final choice without reusing a closed warning.
    #[gtk::test]
    #[allow(deprecated)]
    fn export_overwrite_prompt_only_continues_when_replace_is_confirmed() {
        adw::init().expect("libadwaita initializes");
        for response in ["cancel", "replace"] {
            let count = Rc::new(Cell::new(0));
            let calls = count.clone();
            let dialog = build_export_overwrite_prompt(Path::new("/tmp/Report & Sales.csv"),
                move || calls.set(calls.get() + 1));
            assert_eq!(dialog.heading().as_deref(), Some("Replace existing file?"));
            assert_eq!(dialog.body(),
                "A file named “Report & Sales.csv” already exists. Replacing it will overwrite its contents.");
            assert_eq!(dialog.default_response().as_deref(), Some("cancel"));
            assert_eq!(dialog.close_response(), "cancel");
            assert_eq!(dialog.response_appearance("replace"), adw::ResponseAppearance::Destructive);
            dialog.response(response);
            assert_eq!(count.get(), i32::from(response == "replace"));
            // Duplicate responses must never overwrite a file twice or approve after cancellation.
            dialog.response("replace");
            assert_eq!(count.get(), i32::from(response == "replace"));
        }
    }

    /// Keep the standard prompt as a modal standalone window attached to the export window.
    #[gtk::test]
    #[allow(deprecated)]
    fn export_overwrite_prompt_is_modal_and_transient_for_export_window() {
        adw::init().expect("libadwaita initializes");
        let parent = gtk::Window::new();
        let export_dialog = AkhExportDialog::new();
        export_dialog.show_modal(&parent);
        let dialog = build_export_overwrite_prompt(Path::new("/tmp/report.csv"), || {});
        dialog.set_transient_for(Some(export_dialog.window()));
        dialog.present();
        assert!(dialog.is_modal());
        assert_eq!(dialog.transient_for().as_ref(), Some(export_dialog.window()));
        dialog.close();
        export_dialog.window().close();
    }

    /// Verifies the export failure dialog simplifies permission errors into a user-facing path message.
    #[gtk::test]
    fn export_dialog_formats_permission_failures_as_simplified_path_messages() {
        let target_path = PathBuf::from("/tmp/akhsia-export-report.csv");
        let dialog = build_export_failure_dialog(
            target_path.as_path(),
            "Unable to create CSV export /tmp/akhsia-export-report.csv: Permission denied (os error 13)",
        );

        assert_eq!(
            dialog.alert().body(),
            "File /tmp/akhsia-export-report.csv cannot be saved. You do not have sufficient permission to write to the selected location.",
            "Permission failures should be simplified into a consistent user-facing message."
        );
    }

    /// Verifies the export result handler closes the dialog only after a successful result.
    #[gtk::test]
    fn export_dialog_with_reveal_unchecked_closes_without_revealing_the_file() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        let revealed_paths = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let reveal_paths = revealed_paths.clone();

        handle_export_result(
            &dialog,
            &parent,
            Path::new("/tmp/akhsia-export-report.csv"),
            false,
            Ok(()),
            move |path| reveal_paths.borrow_mut().push(path.to_path_buf()),
        );

        assert!(
            !dialog.window().is_visible(),
            "The export dialog should close after a successful export result."
        );
        assert!(
            revealed_paths.borrow().is_empty(),
            "The export result handler should not reveal the file when the checkbox is unchecked."
        );
    }

    /// The progress dialog is a window of its own, so a finished export has to take it away with the export window.
    #[gtk::test]
    fn a_finished_export_takes_its_progress_dialog_away() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        dialog.set_export_busy_state(true);
        let progress = dialog.progress_dialog().unwrap();
        let context = glib::MainContext::default();
        for _ in 0..100 {
            while context.iteration(false) {}
            if progress.is_presented() {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        assert!(progress.is_presented(), "a slow export shows it");

        handle_export_result(&dialog, &parent, Path::new("/tmp/akhsia-export-report.xlsx"), false, Ok(()), |_| {});
        assert!(!progress.is_presented(), "and it goes when the export is over");
    }

    /// Verifies successful exports reveal the file when the option is enabled.
    #[gtk::test]
    fn export_dialog_with_reveal_checked_reveals_the_exported_file() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        let revealed_paths = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let reveal_paths = revealed_paths.clone();
        let target_path = PathBuf::from("/tmp/akhsia-export-report.csv");

        handle_export_result(
            &dialog,
            &parent,
            target_path.as_path(),
            true,
            Ok(()),
            move |path| reveal_paths.borrow_mut().push(path.to_path_buf()),
        );

        assert!(
            !dialog.window().is_visible(),
            "The export dialog should close after a successful export result."
        );
        assert_eq!(
            revealed_paths.borrow().as_slice(),
            [target_path],
            "The export result handler should reveal the final exported path when the checkbox is checked."
        );
    }

    /// Verifies failed exports keep the dialog open while the error message is rendered separately.
    #[gtk::test]
    fn export_dialog_shows_error_dialog_and_stays_open_on_export_failure() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        let revealed_paths = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let reveal_paths = revealed_paths.clone();

        handle_export_result(
            &dialog,
            &parent,
            Path::new("/tmp/akhsia-export-report.csv"),
            true,
            Err(String::from(
                "Unable to create CSV export /tmp/akhsia-export-report.csv: Permission denied (os error 13)",
            )),
            move |path| reveal_paths.borrow_mut().push(path.to_path_buf()),
        );

        assert!(
            dialog.window().is_visible(),
            "The export dialog should stay open after an export failure."
        );
        assert!(
            revealed_paths.borrow().is_empty(),
            "The export failure path should not reveal the exported file."
        );
    }

    /// Verifies an export the user stopped is not shown as a failure and leaves the dialog ready for another go.
    #[gtk::test]
    fn export_dialog_goes_back_to_normal_without_an_error_when_the_user_stops_the_export() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        dialog.set_export_busy_state(true);
        let revealed_paths = Rc::new(RefCell::new(Vec::<PathBuf>::new()));
        let reveal_paths = revealed_paths.clone();

        handle_export_result(
            &dialog,
            &parent,
            Path::new("/tmp/akhsia-export-report.pdf"),
            true,
            Err(String::from(CANCELLED_MESSAGE)),
            move |path| reveal_paths.borrow_mut().push(path.to_path_buf()),
        );

        assert!(dialog.window().is_visible(), "The dialog stays open to export again.");
        assert!(dialog.window().is_deletable(), "It is not busy any more.");
        assert!(dialog.progress_dialog().is_none(), "The progress dialog is gone.");
        assert!(revealed_paths.borrow().is_empty(), "Nothing was exported to reveal.");
    }

    /// Verifies the export action becomes busy before the export work is handed off.
    #[gtk::test]
    fn export_dialog_sets_the_titlebar_busy_state_when_export_begins() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        let temp_dir = std::env::temp_dir().join(format!(
            "akhsia-export-dialog-busy-state-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&temp_dir).expect("busy-state tests should create a temp dir.");
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();

        assert!(
            !dialog.content().export_spinner().is_visible(),
            "The export spinner should be hidden before export begins."
        );
        assert!(
            !dialog.content().export_spinner().is_spinning(),
            "The export spinner should not animate before export begins."
        );
        assert!(
            dialog.content().export_button().is_sensitive(),
            "The export button should be enabled while the dialog is idle."
        );
        assert!(
            dialog.content().dialog_body().is_sensitive(),
            "The dialog body should be enabled while the dialog is idle."
        );
        assert!(
            dialog.content().titlebar_action_box().is_sensitive(),
            "The titlebar action area should be enabled while the dialog is idle."
        );
        assert!(
            dialog.content().reveal_check_button().is_sensitive(),
            "The Reveal checkbox should be enabled while the dialog is idle."
        );
        assert!(
            dialog.window().is_deletable(),
            "The native close control should be enabled while the dialog is idle."
        );

        dialog.set_export_busy_state(true);

        assert!(
            dialog.content().export_spinner().is_visible(),
            "The export spinner should become visible when export starts."
        );
        assert!(
            dialog.content().export_spinner().is_spinning(),
            "The export spinner should animate while export is running."
        );
        assert!(
            !dialog.content().export_button().is_sensitive(),
            "The export button should be disabled while export is running."
        );
        assert!(
            !dialog.content().dialog_body().is_sensitive(),
            "The dialog body should be disabled while export is running."
        );
        assert!(
            !dialog.content().titlebar_action_box().is_sensitive(),
            "The titlebar action area should be disabled while export is running."
        );
        assert!(
            !dialog.content().reveal_check_button().is_sensitive(),
            "The Reveal checkbox should be disabled while export is running."
        );
        assert!(
            !dialog.window().is_deletable(),
            "The native close control should be disabled while export is running."
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }

    /// Verifies a failed export restores the dialog controls after the spinner is active.
    #[gtk::test]
    fn export_dialog_restores_the_titlebar_after_a_failed_export() {
        let parent = gtk::Window::builder().build();
        let dialog = AkhExportDialog::new();
        dialog.show_modal(&parent);
        let temp_dir = std::env::temp_dir().join(format!(
            "akhsia-export-dialog-failed-state-{}",
            uuid::Uuid::new_v4()
        ));
        std::fs::create_dir_all(&temp_dir).expect("busy-state tests should create a temp dir.");
        dialog
            .content()
            .set_folder_text(temp_dir.display().to_string());
        dialog.content().set_filename_text("report.csv");
        let _ = dialog.refresh_export_validation_state();
        dialog.set_export_busy_state(true);

        handle_export_result(
            &dialog,
            &parent,
            Path::new("/tmp/akhsia-export-report.csv"),
            false,
            Err(String::from(
                "Unable to create CSV export /tmp/akhsia-export-report.csv: Permission denied (os error 13)",
            )),
            |_| {},
        );

        assert!(
            !dialog.content().export_spinner().is_visible(),
            "The export spinner should be hidden again after a failed export."
        );
        assert!(
            !dialog.content().export_spinner().is_spinning(),
            "The export spinner should stop animating after a failed export."
        );
        assert!(
            dialog.content().export_button().is_sensitive(),
            "The export button should be re-enabled after a failed export."
        );
        assert!(
            dialog.content().dialog_body().is_sensitive(),
            "The dialog body should be re-enabled after a failed export."
        );
        assert!(
            dialog.content().titlebar_action_box().is_sensitive(),
            "The titlebar action area should be re-enabled after a failed export."
        );
        assert!(
            dialog.content().reveal_check_button().is_sensitive(),
            "The Reveal checkbox should be re-enabled after a failed export."
        );
        assert!(
            dialog.window().is_deletable(),
            "The native close control should be re-enabled after a failed export."
        );
        assert!(
            dialog.window().is_visible(),
            "The export dialog should stay open after a failed export."
        );

        let _ = std::fs::remove_dir_all(&temp_dir);
    }
}
