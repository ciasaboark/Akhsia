use std::path::Path;

use crate::formatting::FormatSettings;
use crate::locale_format::format_count;
use crate::state::QueryResult;

use super::super::ExportValues;
use super::super::progress::{CANCELLED_MESSAGE, ProgressSink, rows_between_reports};
use super::options::CsvExportOptions;

/// Writes one query result as CSV to the supplied path.
pub(crate) fn export_query_result_to_csv(
    path: &Path,
    query_result: &QueryResult,
    options: &CsvExportOptions,
    formats: &FormatSettings,
) -> Result<(), String> {
    export_query_result_to_csv_with_progress(path, query_result, options, formats, &ProgressSink::none())
}

/// Writes one query result to a CSV file and reports how far along it is.
pub(crate) fn export_query_result_to_csv_with_progress(
    path: &Path,
    query_result: &QueryResult,
    options: &CsvExportOptions,
    formats: &FormatSettings,
    progress: &ProgressSink,
) -> Result<(), String> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(options.delimiter)
        .quote_style(options.quote_style.to_csv_quote_style())
        .from_path(path)
        .map_err(|error| format!("Unable to create CSV export {}: {error}", path.display()))?;

    let values = if options.raw_values { ExportValues::Raw } else { ExportValues::Formatted(formats) };
    let written = write_query_result_csv(&mut writer, query_result, options, values, progress).and_then(|()| {
        progress.report_line("Finishing the file…");
        writer
            .flush()
            .map_err(|error| format!("Unable to finish CSV export {}: {error}", path.display()))
    });
    // An export that was given up on leaves no half-written file behind.
    if progress.is_cancelled() {
        drop(writer);
        let _ = std::fs::remove_file(path);
        return Err(CANCELLED_MESSAGE.to_string());
    }
    written
}

/// Writes one query result as CSV to any writer.
fn write_query_result_csv<W: std::io::Write>(
    writer: &mut csv::Writer<W>,
    query_result: &QueryResult,
    options: &CsvExportOptions,
    values: ExportValues<'_>,
    progress: &ProgressSink,
) -> Result<(), String> {
    let formatters = values.formatters(query_result);
    if options.include_headers {
        writer
            .write_record(
                query_result
                    .columns
                    .iter()
                    .map(|column| column.name.as_str()),
            )
            .map_err(|error| format!("Unable to write CSV headers: {error}"))?;
    }

    let total = query_result.rows.len();
    let between_reports = rows_between_reports(total);
    for (index, row) in query_result.rows.iter().enumerate() {
        if index % between_reports == 0 && progress.is_cancelled() {
            return Err(CANCELLED_MESSAGE.to_string());
        }
        if index % between_reports == 0 && progress.is_listening() {
            progress.report_line(format!("Writing row {} of {}…", format_count(index + 1), format_count(total)));
        }
        writer
            .write_record(
                row.values
                    .iter()
                    .enumerate()
                    .map(|(column, value)| value.display_text(&formatters, column).into_owned()),
            )
            .map_err(|error| format!("Unable to write CSV row: {error}"))?;
    }

    Ok(())
}

/// Returns CSV bytes for tests and future callers that need an in-memory export.
#[cfg(test)]
fn export_query_result_to_csv_bytes(
    query_result: &QueryResult,
    options: &CsvExportOptions,
) -> Result<Vec<u8>, String> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(options.delimiter)
        .quote_style(options.quote_style.to_csv_quote_style())
        .from_writer(Vec::new());
    let defaults = FormatSettings::default();
    let values = if options.raw_values { ExportValues::Raw } else { ExportValues::Formatted(&defaults) };
    write_query_result_csv(&mut writer, query_result, options, values, &ProgressSink::none())?;
    writer
        .into_inner()
        .map_err(|error| format!("Unable to finish CSV bytes: {error}"))
}

#[cfg(test)]
mod tests {
    use super::{export_query_result_to_csv, export_query_result_to_csv_bytes};
    use crate::export::csv::options::{CsvExportOptions, CsvQuoteStyle};
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    /// Builds a small representative query result for export tests.
    fn sample_query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn::new(String::from("id"), None),
                ResultColumn::new(String::from("name"), None),
            ],
            rows: vec![
                ResultRow {
                    values: vec![
                        ResultCell::value(String::from("1")),
                        ResultCell::value(String::from("alpha")),
                    ],
                },
                ResultRow {
                    values: vec![
                        ResultCell::value(String::from("2")),
                        ResultCell::value(String::from("bravo,charlie")),
                    ],
                },
            ].into(),
            row_count: 2,
        }
    }

    /// Returns a unique path in the system temp directory.
    fn unique_temp_path(extension: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!(
            "akhsia-export-test-{}-{extension}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("System clock should be after UNIX epoch for temp filenames.")
                .as_nanos()
        ))
    }

    #[test]
    fn a_csv_export_that_is_given_up_on_leaves_no_file() {
        use crate::export::progress::{CANCELLED_MESSAGE, ExportCancel, ProgressSink};
        let path = std::env::temp_dir().join(format!("akhsia-csv-cancel-{}.csv", uuid::Uuid::new_v4()));
        let cancel = ExportCancel::new();
        cancel.cancel();
        let (sender, _receiver) = std::sync::mpsc::channel();
        let outcome = super::export_query_result_to_csv_with_progress(&path, &sample_query_result(), &CsvExportOptions::default(), &Default::default(), &ProgressSink::with_cancel(sender, cancel));
        assert_eq!(outcome, Err(CANCELLED_MESSAGE.to_string()));
        assert!(!path.exists());
    }

    #[test]
    fn a_csv_export_says_which_row_it_is_writing_and_that_it_is_finishing() {
        use crate::export::progress::{ExportEvent, ProgressSink};
        let rows = (1..=250).map(|n| ResultRow { values: vec![ResultCell::value(n.to_string()), ResultCell::value(String::from("x"))] }).collect::<Vec<_>>();
        let result = QueryResult { columns: vec![ResultColumn::new(String::from("id"), None), ResultColumn::new(String::from("name"), None)], row_count: rows.len(), rows: rows.into() };
        let path = std::env::temp_dir().join(format!("akhsia-csv-progress-{}.csv", uuid::Uuid::new_v4()));
        let (sender, receiver) = std::sync::mpsc::channel();
        super::export_query_result_to_csv_with_progress(&path, &result, &CsvExportOptions::default(), &Default::default(), &ProgressSink::new(sender)).unwrap();
        let lines: Vec<String> = receiver.try_iter().filter_map(|event| if let ExportEvent::Progress(status) = event { status.lines.into_iter().next() } else { None }).collect();
        assert_eq!(lines.first().unwrap(), "Writing row 1 of 250…");
        assert!(lines.len() < 150, "not a report for every row: {}", lines.len());
        assert!(lines.iter().any(|line| line == "Writing row 249 of 250…"));
        assert_eq!(lines.last().unwrap(), "Finishing the file…");
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn csv_export_includes_headers_and_default_quoting() {
        /*
         * Headers are enabled by default because spreadsheet users expect the
         * first row to carry column names when exporting a tabular report.
         */
        let bytes =
            export_query_result_to_csv_bytes(&sample_query_result(), &CsvExportOptions::default())
                .expect("CSV bytes should be generated for a normal query result.");
        let csv_text = String::from_utf8(bytes).expect("CSV output should be UTF-8 text.");

        assert_eq!(
            csv_text, "id,name\n1,alpha\n2,\"bravo,charlie\"\n",
            "CSV output should include headers and quote only fields that need it."
        );
    }

    #[test]
    fn csv_export_can_omit_headers_and_use_a_custom_delimiter() {
        /*
         * Regional spreadsheet settings often expect semicolon-delimited CSV,
         * so the writer has to honor the user-selected delimiter exactly.
         */
        let bytes = export_query_result_to_csv_bytes(
            &sample_query_result(),
            &CsvExportOptions {
                delimiter: b';',
                include_headers: false,
                quote_style: CsvQuoteStyle::Necessary,
                raw_values: false,
            },
        )
        .expect("CSV bytes should be generated with custom delimiter settings.");
        let csv_text = String::from_utf8(bytes).expect("CSV output should be UTF-8 text.");

        assert_eq!(
            csv_text, "1;alpha\n2;bravo,charlie\n",
            "CSV output should omit headers and use the selected delimiter."
        );
    }

    #[test]
    fn csv_export_can_force_all_fields_to_be_quoted() {
        /*
         * Some downstream tools are simpler when every field is quoted, so this
         * verifies that the configured quote style is passed through.
         */
        let bytes = export_query_result_to_csv_bytes(
            &sample_query_result(),
            &CsvExportOptions {
                delimiter: b',',
                include_headers: true,
                quote_style: CsvQuoteStyle::Always,
                raw_values: false,
            },
        )
        .expect("CSV bytes should be generated when all fields are quoted.");
        let csv_text = String::from_utf8(bytes).expect("CSV output should be UTF-8 text.");

        assert_eq!(
            csv_text, "\"id\",\"name\"\n\"1\",\"alpha\"\n\"2\",\"bravo,charlie\"\n",
            "CSV output should quote every field when requested."
        );
    }

    #[test]
    fn csv_export_writes_to_disk() {
        /*
         * The UI path writes to a filesystem path, so the pure writer is also
         * exercised through its real file-output entry point.
         */
        let path = unique_temp_path("csv");
        export_query_result_to_csv(&path, &sample_query_result(), &CsvExportOptions::default(), &crate::formatting::FormatSettings::default())
            .expect("CSV export should write a file.");

        let csv_text =
            std::fs::read_to_string(&path).expect("CSV export file should be readable as text.");
        let _ = std::fs::remove_file(&path);

        assert!(
            csv_text.starts_with("id,name\n"),
            "CSV file should contain the expected header row."
        );
    }
    /// Writes the result through the real file entry point and returns the text.
    fn export_text(options: &CsvExportOptions, formats: &crate::formatting::FormatSettings) -> String {
        let path = unique_temp_path("csv-values");
        export_query_result_to_csv(&path, &sample_query_result(), options, formats).expect("CSV export should write a file.");
        let text = std::fs::read_to_string(&path).expect("CSV export file should be readable as text.");
        let _ = std::fs::remove_file(&path);
        text
    }

    #[test]
    fn exports_use_the_application_formats_unless_raw_values_are_requested() {
        use crate::formatting::{FormatSettings, NumberFormat, NumberMode};
        let formats = FormatSettings {
            numbers: NumberFormat { mode: NumberMode::Number, template: "0.00".into(), currency: "USD".into(), ..NumberFormat::default() },
            ..FormatSettings::default()
        };

        let formatted = export_text(&CsvExportOptions::default(), &formats);
        assert!(formatted.starts_with("id,name\n1.00,alpha\n"), "formatted export: {formatted:?}");

        let raw = export_text(&CsvExportOptions { raw_values: true, ..CsvExportOptions::default() }, &formats);
        assert!(raw.starts_with("id,name\n1,alpha\n"), "raw export: {raw:?}");
    }
}
