use std::path::Path;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::format::ExportFormat;

/// Opens the export destination dialog and reports the selected output format.
pub(crate) fn show_export_save_dialog(
    parent: &gtk::ApplicationWindow,
    report_title: &str,
    on_accept: impl Fn(std::path::PathBuf, ExportFormat) + 'static,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title("Export Report")
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_button("Cancel", gtk::ResponseType::Cancel);
    dialog.add_button("Export", gtk::ResponseType::Accept);
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.set_current_name(&format!("{report_title}.csv"));

    let csv_filter = export_csv_file_filter();
    let xlsx_filter = export_xlsx_file_filter();
    dialog.add_filter(&csv_filter);
    dialog.add_filter(&xlsx_filter);
    dialog.add_filter(&all_files_filter());
    dialog.set_filter(&csv_filter);

    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            let format = selected_export_format(&path, dialog.filter());
            on_accept(path, format);
        }
        dialog.close();
    });
    dialog.present();
}

/// Builds the CSV export filter used by the export save dialog.
fn export_csv_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Delimited Text (*.csv, *.tsv, *.psv)"));
    filter.add_pattern("*.csv");
    filter.add_pattern("*.tsv");
    filter.add_pattern("*.psv");
    filter
}

/// Builds the XLSX export filter used by the export save dialog.
fn export_xlsx_file_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("Excel Workbook (*.xlsx, *.xls)"));
    filter.add_pattern("*.xlsx");
    filter.add_pattern("*.xls");
    filter
}

/// Builds a permissive fallback filter for users who want custom extensions.
fn all_files_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("All Files"));
    filter.add_pattern("*");
    filter
}

/// Returns the export format implied by the selected GTK file filter.
fn export_format_from_filter(filter: Option<gtk::FileFilter>) -> Option<ExportFormat> {
    match filter.and_then(|filter| filter.name()).as_deref() {
        Some("Delimited Text (*.csv, *.tsv, *.psv)") => Some(ExportFormat::Csv),
        Some("Excel Workbook (*.xlsx, *.xls)") => Some(ExportFormat::Xlsx),
        _ => None,
    }
}

/// Resolves the export format from the explicit filter, then the path extension.
fn selected_export_format(path: &Path, filter: Option<gtk::FileFilter>) -> ExportFormat {
    /*
     * The file filter is the user's explicit format choice. If the fallback
     * "All Files" filter is selected, then the typed extension decides the
     * format, with CSV as the safest default.
     */
    export_format_from_filter(filter)
        .or_else(|| ExportFormat::from_path(path))
        .unwrap_or(ExportFormat::Csv)
}
