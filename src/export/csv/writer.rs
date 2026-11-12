use std::path::Path;

use crate::state::QueryResult;

use super::options::CsvExportOptions;

/// Writes one query result as CSV to the supplied path.
pub(crate) fn export_query_result_to_csv(
    path: &Path,
    query_result: &QueryResult,
    options: &CsvExportOptions,
) -> Result<(), String> {
    let mut writer = csv::WriterBuilder::new()
        .delimiter(options.delimiter)
        .quote_style(options.quote_style.to_csv_quote_style())
        .from_path(path)
        .map_err(|error| format!("Unable to create CSV export {}: {error}", path.display()))?;

    write_query_result_csv(&mut writer, query_result, options)?;
    writer
        .flush()
        .map_err(|error| format!("Unable to finish CSV export {}: {error}", path.display()))
}

/// Writes one query result as CSV to any writer.
fn write_query_result_csv<W: std::io::Write>(
    writer: &mut csv::Writer<W>,
    query_result: &QueryResult,
    options: &CsvExportOptions,
) -> Result<(), String> {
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

    for row in &query_result.rows {
        writer
            .write_record(row.values.iter().map(|value| value.text_or_null()))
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
    write_query_result_csv(&mut writer, query_result, options)?;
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
                ResultColumn {
                    name: String::from("id"),
                    source: None,
                },
                ResultColumn {
                    name: String::from("name"),
                    source: None,
                },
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
            ],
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
        export_query_result_to_csv(&path, &sample_query_result(), &CsvExportOptions::default())
            .expect("CSV export should write a file.");

        let csv_text =
            std::fs::read_to_string(&path).expect("CSV export file should be readable as text.");
        let _ = std::fs::remove_file(&path);

        assert!(
            csv_text.starts_with("id,name\n"),
            "CSV file should contain the expected header row."
        );
    }
}
