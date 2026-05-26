use std::path::{Path, PathBuf};

use relm4::gtk;
use relm4::gtk::gio;
use relm4::gtk::prelude::*;

use super::csv::{CsvExportOptions, CsvQuoteStyle, parse_csv_delimiter};
use super::format::ExportFormat;
use crate::i18n::trc;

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

/// Opens the export options window, then asks for the destination path.
pub(crate) fn show_export_options_dialog(
    parent: &gtk::ApplicationWindow,
    report_title: &str,
    is_multi_query_report: bool,
    initial_dir: Option<&Path>,
    on_accept: impl Fn(PathBuf, ExportRequest) + Clone + 'static,
) {
    install_export_dialog_css();

    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("Export Report")
        .default_width(460)
        .default_height(360)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let format_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let format_label = gtk::Label::new(Some("Export as"));
    format_label.set_xalign(0.0);
    let format_combo = gtk::ComboBoxText::new();
    format_combo.append(Some("xlsx"), "Excel Workbook (.xlsx)");
    format_combo.append(Some("csv"), "Delimited Text (.csv, .tsv, .psv)");
    format_combo.set_active_id(Some("xlsx"));
    format_row.append(&format_label);
    format_row.append(&format_combo);

    let explanation_label = gtk::Label::new(None);
    explanation_label.set_xalign(0.0);
    explanation_label.set_wrap(true);

    let warning_label = gtk::Label::new(None);
    warning_label.set_xalign(0.0);
    warning_label.set_wrap(true);
    warning_label.add_css_class("warning");

    let options_stack = gtk::Stack::new();
    options_stack.set_hexpand(true);
    options_stack.set_vexpand(false);
    let csv_options = CsvOptionsControls::new();
    let xlsx_options = no_options_message();
    options_stack.add_named(&xlsx_options, Some("xlsx"));
    options_stack.add_named(&csv_options.root, Some("csv"));
    options_stack.set_visible_child_name("xlsx");

    let error_label = gtk::Label::new(None);
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.add_css_class("error");

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::Fill);
    let footer_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    let cancel_button = gtk::Button::with_label("Cancel");
    let export_button = gtk::Button::with_label("Export As");
    export_button.add_css_class("suggested-action");
    footer.append(&footer_spacer);
    footer.append(&cancel_button);
    footer.append(&export_button);

    root.append(&format_row);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&explanation_label);
    root.append(&warning_label);
    root.append(&options_stack);
    root.append(&error_label);
    root.append(&spacer);
    root.append(&footer);
    dialog.set_child(Some(&root));

    update_format_text(
        &format_combo,
        &explanation_label,
        &warning_label,
        &options_stack,
        is_multi_query_report,
    );

    {
        let explanation_label = explanation_label.clone();
        let warning_label = warning_label.clone();
        let options_stack = options_stack.clone();
        format_combo.connect_changed(move |combo| {
            update_format_text(
                combo,
                &explanation_label,
                &warning_label,
                &options_stack,
                is_multi_query_report,
            );
        });
    }

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| dialog.close());
    }

    {
        let parent = parent.clone();
        let dialog = dialog.clone();
        let report_title = report_title.to_string();
        let initial_dir = initial_dir.map(Path::to_path_buf);
        let error_label = error_label.clone();
        let format_combo = format_combo.clone();
        let csv_options = csv_options.clone();
        export_button.connect_clicked(move |_| {
            let request = match export_request_from_controls(&format_combo, &csv_options) {
                Ok(request) => request,
                Err(error) => {
                    error_label.set_text(&error);
                    return;
                }
            };

            error_label.set_text("");
            dialog.close();
            show_export_save_dialog(
                &parent,
                &report_title,
                initial_dir.as_deref(),
                request,
                on_accept.clone(),
            );
        });
    }

    dialog.present();
}

/// Opens the destination chooser after export options are known.
fn show_export_save_dialog(
    parent: &gtk::ApplicationWindow,
    report_title: &str,
    initial_dir: Option<&Path>,
    request: ExportRequest,
    on_accept: impl Fn(PathBuf, ExportRequest) + 'static,
) {
    let dialog = gtk::FileChooserDialog::builder()
        .title(trc("export.save_dialog.title", "Export Report As"))
        .transient_for(parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_button(
        &trc("export.save_dialog.cancel", "Cancel"),
        gtk::ResponseType::Cancel,
    );
    dialog.add_button(
        &trc("export.save_dialog.export", "Export"),
        gtk::ResponseType::Accept,
    );
    dialog.set_default_response(gtk::ResponseType::Accept);
    dialog.set_current_name(&format!("{report_title}.{}", request.suggested_extension()));
    set_file_chooser_current_folder(&dialog, initial_dir);

    match request.format() {
        ExportFormat::Csv => dialog.add_filter(&export_csv_file_filter()),
        ExportFormat::Xlsx => dialog.add_filter(&export_xlsx_file_filter()),
    }
    dialog.add_filter(&all_files_filter());

    dialog.connect_response(move |dialog, response| {
        if response == gtk::ResponseType::Accept
            && let Some(file) = dialog.file()
            && let Some(path) = file.path()
        {
            on_accept(path, request.clone());
        }
        dialog.close();
    });
    dialog.present();
}

/// Stores the GTK controls that define CSV export options.
#[derive(Clone)]
struct CsvOptionsControls {
    /// Root widget for the CSV configuration section.
    root: gtk::Box,
    /// Delimiter option for comma-separated output.
    comma_delimiter: gtk::CheckButton,
    /// Delimiter option for tab-separated output.
    tab_delimiter: gtk::CheckButton,
    /// Delimiter option for pipe-separated output.
    pipe_delimiter: gtk::CheckButton,
    /// Delimiter option for a custom single-byte delimiter.
    other_delimiter: gtk::CheckButton,
    /// Entry used when the custom delimiter option is active.
    delimiter_entry: gtk::Entry,
    /// Checkbox controlling whether headers are written.
    headers_check: gtk::CheckButton,
    /// Dropdown controlling CSV quote behavior.
    quote_combo: gtk::ComboBoxText,
}

impl CsvOptionsControls {
    /// Builds the CSV configuration controls shown inside the export dialog.
    fn new() -> Self {
        let root = gtk::Box::new(gtk::Orientation::Vertical, 10);

        let grid = gtk::Grid::new();
        grid.set_column_spacing(12);
        grid.set_row_spacing(8);

        let delimiter_label = gtk::Label::new(Some("Delimiter"));
        delimiter_label.set_xalign(0.0);
        delimiter_label.set_valign(gtk::Align::Start);

        let delimiter_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
        let comma_delimiter = gtk::CheckButton::with_label("Comma (,)");
        comma_delimiter.set_active(true);
        let tab_delimiter = gtk::CheckButton::with_label("Tab");
        tab_delimiter.set_group(Some(&comma_delimiter));
        let pipe_delimiter = gtk::CheckButton::with_label("Pipe (|)");
        pipe_delimiter.set_group(Some(&comma_delimiter));
        let other_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
        let other_delimiter = gtk::CheckButton::with_label("Other");
        other_delimiter.set_group(Some(&comma_delimiter));
        let delimiter_entry = gtk::Entry::new();
        delimiter_entry.set_width_chars(4);
        delimiter_entry.set_max_length(1);
        other_row.append(&other_delimiter);
        other_row.append(&delimiter_entry);

        delimiter_box.append(&comma_delimiter);
        delimiter_box.append(&tab_delimiter);
        delimiter_box.append(&pipe_delimiter);
        delimiter_box.append(&other_row);

        let headers_label = gtk::Label::new(Some("Include headers"));
        headers_label.set_xalign(0.0);
        let headers_check = gtk::CheckButton::new();
        headers_check.set_active(true);

        let quote_label = gtk::Label::new(Some("Quote style"));
        quote_label.set_xalign(0.0);
        let quote_combo = gtk::ComboBoxText::new();
        quote_combo.append(Some("necessary"), "Necessary");
        quote_combo.append(Some("always"), "Always");
        quote_combo.append(Some("never"), "Never");
        quote_combo.append(Some("non-numeric"), "Non-numeric");
        quote_combo.set_active_id(Some("necessary"));

        grid.attach(&delimiter_label, 0, 0, 1, 1);
        grid.attach(&delimiter_box, 1, 0, 1, 1);
        grid.attach(&headers_label, 0, 1, 1, 1);
        grid.attach(&headers_check, 1, 1, 1, 1);
        grid.attach(&quote_label, 0, 2, 1, 1);
        grid.attach(&quote_combo, 1, 2, 1, 1);

        root.append(&grid);

        Self {
            root,
            comma_delimiter,
            tab_delimiter,
            pipe_delimiter,
            other_delimiter,
            delimiter_entry,
            headers_check,
            quote_combo,
        }
    }
}

/// Builds the fallback message for formats without configurable options.
fn no_options_message() -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let label = gtk::Label::new(Some("No configuration options available for this format."));
    label.set_xalign(0.0);
    root.append(&label);
    root
}

/// Updates the explanatory and warning text for the selected export format.
fn update_format_text(
    format_combo: &gtk::ComboBoxText,
    explanation_label: &gtk::Label,
    warning_label: &gtk::Label,
    options_stack: &gtk::Stack,
    is_multi_query_report: bool,
) {
    match selected_format_id(format_combo).as_str() {
        "csv" => {
            explanation_label.set_text(
                "Delimited text exports the active query tab as plain text that can be opened by spreadsheets, scripts, and other tools.",
            );
            if is_multi_query_report {
                warning_label
                    .set_text("Only the active query tab will be included in this export.");
                warning_label.set_visible(true);
            } else {
                warning_label.set_text("");
                warning_label.set_visible(false);
            }
            options_stack.set_visible_child_name("csv");
        }
        _ => {
            explanation_label.set_text(
                "Excel workbooks preserve tabular results in a spreadsheet file. Multi-query reports are exported with one worksheet per query tab.",
            );
            warning_label.set_text("");
            warning_label.set_visible(false);
            options_stack.set_visible_child_name("xlsx");
        }
    }
}

/// Reads the selected format id, defaulting to XLSX.
fn selected_format_id(format_combo: &gtk::ComboBoxText) -> String {
    format_combo
        .active_id()
        .map(|value| value.to_string())
        .unwrap_or_else(|| String::from("xlsx"))
}

/// Builds the export request represented by the current controls.
fn export_request_from_controls(
    format_combo: &gtk::ComboBoxText,
    csv_options: &CsvOptionsControls,
) -> Result<ExportRequest, String> {
    if selected_format_id(format_combo) == "csv" {
        return Ok(ExportRequest::Csv {
            options: CsvExportOptions {
                delimiter: selected_csv_delimiter(csv_options)?,
                include_headers: csv_options.headers_check.is_active(),
                quote_style: selected_csv_quote_style(&csv_options.quote_combo),
            },
        });
    }

    Ok(ExportRequest::Xlsx)
}

/// Returns the delimiter selected in the CSV options controls.
fn selected_csv_delimiter(csv_options: &CsvOptionsControls) -> Result<u8, String> {
    if csv_options.comma_delimiter.is_active() {
        return Ok(b',');
    }
    if csv_options.tab_delimiter.is_active() {
        return Ok(b'\t');
    }
    if csv_options.pipe_delimiter.is_active() {
        return Ok(b'|');
    }
    if csv_options.other_delimiter.is_active() {
        return parse_csv_delimiter(csv_options.delimiter_entry.text().as_str());
    }

    Ok(b',')
}

/// Returns the selected CSV quote style from the options controls.
fn selected_csv_quote_style(combo: &gtk::ComboBoxText) -> CsvQuoteStyle {
    match combo.active_id().as_deref() {
        Some("always") => CsvQuoteStyle::Always,
        Some("never") => CsvQuoteStyle::Never,
        Some("non-numeric") => CsvQuoteStyle::NonNumeric,
        _ => CsvQuoteStyle::Necessary,
    }
}

/// Installs export-dialog styling that can still follow the active GTK theme.
fn install_export_dialog_css() {
    let provider = gtk::CssProvider::new();
    provider.load_from_data(
        "
        label.warning {
            color: @warning_color;
        }
        ",
    );

    if let Some(display) = gtk::gdk::Display::default() {
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    }
}

/// Applies an initial folder to a file chooser when the folder is valid.
fn set_file_chooser_current_folder(dialog: &gtk::FileChooserDialog, folder: Option<&Path>) {
    let Some(folder) = folder else {
        return;
    };

    let file = gio::File::for_path(folder);
    if let Err(error) = dialog.set_current_folder(Some(&file)) {
        eprintln!(
            "Unable to set file chooser folder to {}: {error}",
            folder.display()
        );
    }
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
    filter.set_name(Some("Excel Workbook (*.xlsx)"));
    filter.add_pattern("*.xlsx");
    filter
}

/// Builds a permissive fallback filter for users who want custom extensions.
fn all_files_filter() -> gtk::FileFilter {
    let filter = gtk::FileFilter::new();
    filter.set_name(Some("All Files"));
    filter.add_pattern("*");
    filter
}
