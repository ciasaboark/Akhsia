use std::path::PathBuf;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::options::{
    CsvExportOptions, CsvQuoteStyle, parse_csv_delimiter, suggested_csv_delimiter_for_path,
};

/// Opens the CSV-specific options dialog before writing the export file.
pub(crate) fn show_csv_export_options_dialog(
    parent: &gtk::ApplicationWindow,
    path: PathBuf,
    on_accept: impl Fn(PathBuf, CsvExportOptions) + 'static,
) {
    let dialog = gtk::Window::builder()
        .application(&relm4::main_application())
        .title("CSV Export Options")
        .default_width(380)
        .default_height(240)
        .modal(true)
        .transient_for(parent)
        .build();

    let root = gtk::Box::new(gtk::Orientation::Vertical, 12);
    root.set_margin_top(12);
    root.set_margin_bottom(12);
    root.set_margin_start(12);
    root.set_margin_end(12);

    let grid = gtk::Grid::new();
    grid.set_column_spacing(12);
    grid.set_row_spacing(8);

    let delimiter_label = gtk::Label::new(Some("Delimiter"));
    delimiter_label.set_xalign(0.0);
    delimiter_label.set_valign(gtk::Align::Start);

    let delimiter_box = gtk::Box::new(gtk::Orientation::Vertical, 4);
    let tab_delimiter = gtk::CheckButton::with_label("Tab");
    let space_delimiter = gtk::CheckButton::with_label("Space");
    space_delimiter.set_group(Some(&tab_delimiter));
    let newline_delimiter = gtk::CheckButton::with_label("Newline");
    newline_delimiter.set_group(Some(&tab_delimiter));
    let other_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let other_delimiter = gtk::CheckButton::with_label("Other");
    other_delimiter.set_group(Some(&tab_delimiter));
    let delimiter_entry = gtk::Entry::new();
    delimiter_entry.set_width_chars(4);
    delimiter_entry.set_max_length(1);
    other_row.append(&other_delimiter);
    other_row.append(&delimiter_entry);

    delimiter_box.append(&tab_delimiter);
    delimiter_box.append(&space_delimiter);
    delimiter_box.append(&newline_delimiter);
    delimiter_box.append(&other_row);
    apply_initial_delimiter_selection(
        suggested_csv_delimiter_for_path(&path),
        &tab_delimiter,
        &space_delimiter,
        &newline_delimiter,
        &other_delimiter,
        &delimiter_entry,
    );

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

    let error_label = gtk::Label::new(None);
    error_label.set_xalign(0.0);
    error_label.set_wrap(true);
    error_label.add_css_class("error");

    let spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    spacer.set_vexpand(true);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_halign(gtk::Align::End);
    let cancel_button = gtk::Button::with_label("Cancel");
    let export_button = gtk::Button::with_label("Export");
    footer.append(&cancel_button);
    footer.append(&export_button);

    root.append(&grid);
    root.append(&error_label);
    root.append(&spacer);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));
    root.append(&footer);
    dialog.set_child(Some(&root));

    {
        let dialog = dialog.clone();
        cancel_button.connect_clicked(move |_| dialog.close());
    }

    {
        let dialog = dialog.clone();
        let error_label = error_label.clone();
        export_button.connect_clicked(move |_| {
            let delimiter = match selected_csv_delimiter(
                &tab_delimiter,
                &space_delimiter,
                &newline_delimiter,
                &delimiter_entry,
            ) {
                Ok(delimiter) => delimiter,
                Err(error) => {
                    error_label.set_text(&error);
                    return;
                }
            };

            on_accept(
                path.clone(),
                CsvExportOptions {
                    delimiter,
                    include_headers: headers_check.is_active(),
                    quote_style: selected_csv_quote_style(&quote_combo),
                },
            );
            dialog.close();
        });
    }

    dialog.present();
}

/// Applies the delimiter selection inferred from the export filename.
fn apply_initial_delimiter_selection(
    delimiter: u8,
    tab_button: &gtk::CheckButton,
    space_button: &gtk::CheckButton,
    newline_button: &gtk::CheckButton,
    other_button: &gtk::CheckButton,
    other_entry: &gtk::Entry,
) {
    match delimiter {
        b'\t' => tab_button.set_active(true),
        b' ' => space_button.set_active(true),
        b'\n' => newline_button.set_active(true),
        delimiter => {
            other_button.set_active(true);
            other_entry.set_text(&(delimiter as char).to_string());
        }
    }
}

/// Returns the delimiter selected in the CSV options dialog.
fn selected_csv_delimiter(
    tab_button: &gtk::CheckButton,
    space_button: &gtk::CheckButton,
    newline_button: &gtk::CheckButton,
    other_entry: &gtk::Entry,
) -> Result<u8, String> {
    if tab_button.is_active() {
        return Ok(b'\t');
    }
    if space_button.is_active() {
        return Ok(b' ');
    }
    if newline_button.is_active() {
        return Ok(b'\n');
    }

    parse_csv_delimiter(other_entry.text().as_str())
}

/// Returns the selected CSV quote style from the options dialog.
fn selected_csv_quote_style(combo: &gtk::ComboBoxText) -> CsvQuoteStyle {
    match combo.active_id().as_deref() {
        Some("always") => CsvQuoteStyle::Always,
        Some("never") => CsvQuoteStyle::Never,
        Some("non-numeric") => CsvQuoteStyle::NonNumeric,
        _ => CsvQuoteStyle::Necessary,
    }
}
