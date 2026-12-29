use std::path::Path;

use crate::locale_format::format_count;
use crate::state::QueryResult;

use super::super::ExportValues;
use super::super::progress::{CANCELLED_MESSAGE, ExportStatus, ProgressSink, rows_between_reports};

/// Describes one worksheet that should be written into an XLSX workbook.
pub(crate) struct XlsxWorksheetExport<'a> {
    /// User-facing worksheet name.
    pub(crate) name: String,
    /// Query result rendered into this worksheet.
    pub(crate) query_result: &'a QueryResult,
}

/// Writes one query result as an Excel workbook to the supplied path.
#[cfg(test)]
fn export_query_result_to_xlsx(path: &Path, query_result: &QueryResult) -> Result<(), String> {
    export_query_results_to_xlsx(
        path,
        &[XlsxWorksheetExport {
            name: String::from("Query 1"),
            query_result,
        }],
        ExportValues::Raw,
    )
}

/// Writes one or more query results as worksheets in an Excel workbook.
pub(crate) fn export_query_results_to_xlsx(
    path: &Path,
    worksheets: &[XlsxWorksheetExport<'_>],
    values: ExportValues<'_>,
) -> Result<(), String> {
    export_query_results_to_xlsx_with_progress(path, worksheets, values, &ProgressSink::none())
}

/// Writes one or more query results as worksheets in an Excel workbook and reports how far along it is.
pub(crate) fn export_query_results_to_xlsx_with_progress(
    path: &Path,
    worksheets: &[XlsxWorksheetExport<'_>],
    values: ExportValues<'_>,
    progress: &ProgressSink,
) -> Result<(), String> {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    for (index, worksheet_export) in worksheets.iter().enumerate() {
        let worksheet = workbook.add_worksheet();
        let sheet_name = unique_sheet_name(worksheets, index);
        worksheet
            .set_name(&sheet_name)
            .map_err(|error| format!("Unable to name XLSX worksheet: {error}"))?;

        for (column_index, column) in worksheet_export.query_result.columns.iter().enumerate() {
            worksheet
                .write_string(0, column_index as u16, &column.name)
                .map_err(|error| format!("Unable to write XLSX header: {error}"))?;
        }

        let formatters = values.formatters(worksheet_export.query_result);
        let total = worksheet_export.query_result.rows.len();
        let between_reports = rows_between_reports(total);
        for (row_index, row) in worksheet_export.query_result.rows.iter().enumerate() {
            if row_index % between_reports == 0 && progress.is_cancelled() {
                return Err(CANCELLED_MESSAGE.to_string());
            }
            if row_index % between_reports == 0 && progress.is_listening() {
                progress.report(ExportStatus {
                    lines: vec![
                        sheets_done_line(index, worksheets.len()),
                        format!("Writing {sheet_name}, row {} of {}…", format_count(row_index + 1), format_count(total)),
                    ],
                });
            }
            let worksheet_row = (row_index + 1) as u32;
            for (column_index, value) in row.values.iter().enumerate() {
                worksheet
                    .write_string(worksheet_row, column_index as u16, &*value.display_text(&formatters, column_index))
                    .map_err(|error| format!("Unable to write XLSX cell: {error}"))?;
            }
        }
    }

    if progress.is_cancelled() {
        return Err(CANCELLED_MESSAGE.to_string());
    }
    progress.report(ExportStatus { lines: vec![sheets_done_line(worksheets.len(), worksheets.len()), String::from("Saving the workbook…")] });
    let saved = workbook
        .save(path)
        .map_err(|error| format!("Unable to write XLSX export {}: {error}", path.display()));
    // Saving cannot be interrupted, so an export given up on meanwhile is taken back afterwards.
    if progress.is_cancelled() {
        let _ = std::fs::remove_file(path);
        return Err(CANCELLED_MESSAGE.to_string());
    }
    saved
}

/// The headline of the progress: how many of the sheets are written.
fn sheets_done_line(done: usize, total: usize) -> String {
    format!("Total progress: {} of {} {}", format_count(done), format_count(total), if total == 1 { "sheet" } else { "sheets" })
}

/// Returns a unique Excel-safe sheet name for one worksheet.
fn unique_sheet_name(worksheets: &[XlsxWorksheetExport<'_>], index: usize) -> String {
    let base_name = excel_safe_sheet_name(
        worksheets
            .get(index)
            .map(|worksheet| worksheet.name.as_str())
            .unwrap_or("Query"),
    );
    if !worksheets
        .iter()
        .take(index)
        .any(|worksheet| excel_safe_sheet_name(&worksheet.name).eq_ignore_ascii_case(&base_name))
    {
        return base_name;
    }

    for suffix in 2..=9999 {
        let suffix_text = format!(" ({suffix})");
        let max_base_chars = 31usize.saturating_sub(suffix_text.chars().count());
        let mut candidate = base_name.chars().take(max_base_chars).collect::<String>();
        candidate.push_str(&suffix_text);
        if !worksheets.iter().take(index).any(|worksheet| {
            excel_safe_sheet_name(&worksheet.name).eq_ignore_ascii_case(&candidate)
        }) {
            return candidate;
        }
    }

    format!("Query {}", index + 1)
}

/// Converts a report query name into a valid Excel worksheet name.
fn excel_safe_sheet_name(raw_name: &str) -> String {
    let sanitized = raw_name
        .trim()
        .chars()
        .map(|character| match character {
            ':' | '\\' | '/' | '?' | '*' | '[' | ']' => ' ',
            character => character,
        })
        .collect::<String>();
    let sanitized = sanitized.trim();
    let source = if sanitized.is_empty() {
        "Query"
    } else {
        sanitized
    };
    source.chars().take(31).collect()
}

#[cfg(test)]
mod tests {
    use super::{
        XlsxWorksheetExport, excel_safe_sheet_name, export_query_result_to_xlsx,
        export_query_results_to_xlsx, unique_sheet_name,
    };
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
                        ResultCell::value(String::from("bravo")),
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
    fn an_xlsx_export_says_which_sheet_and_row_it_is_writing_and_that_it_is_saving() {
        use crate::export::ExportValues;
        use crate::export::progress::{ExportEvent, ProgressSink};
        let first = sample_query_result();
        let second = sample_query_result();
        let worksheets = [
            XlsxWorksheetExport { name: String::from("Sales"), query_result: &first },
            XlsxWorksheetExport { name: String::from("Returns"), query_result: &second },
        ];
        let path = std::env::temp_dir().join(format!("akhsia-xlsx-progress-{}.xlsx", uuid::Uuid::new_v4()));
        let (sender, receiver) = std::sync::mpsc::channel();
        super::export_query_results_to_xlsx_with_progress(&path, &worksheets, ExportValues::Raw, &ProgressSink::new(sender)).unwrap();
        let statuses: Vec<Vec<String>> = receiver.try_iter().filter_map(|event| if let ExportEvent::Progress(status) = event { Some(status.lines) } else { None }).collect();
        assert_eq!(statuses.first().unwrap(), &["Total progress: 0 of 2 sheets", "Writing Sales, row 1 of 2…"]);
        assert!(statuses.iter().any(|lines| lines == &["Total progress: 1 of 2 sheets", "Writing Returns, row 1 of 2…"]));
        assert_eq!(statuses.last().unwrap(), &["Total progress: 2 of 2 sheets", "Saving the workbook…"]);
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn an_xlsx_export_that_is_given_up_on_leaves_no_file() {
        use crate::export::ExportValues;
        use crate::export::progress::{CANCELLED_MESSAGE, ExportCancel, ProgressSink};
        let result = sample_query_result();
        let worksheets = [XlsxWorksheetExport { name: String::from("Sales"), query_result: &result }];
        let path = std::env::temp_dir().join(format!("akhsia-xlsx-cancel-{}.xlsx", uuid::Uuid::new_v4()));
        let cancel = ExportCancel::new();
        cancel.cancel();
        let (sender, _receiver) = std::sync::mpsc::channel();
        let outcome = super::export_query_results_to_xlsx_with_progress(&path, &worksheets, ExportValues::Raw, &ProgressSink::with_cancel(sender, cancel));
        assert_eq!(outcome, Err(CANCELLED_MESSAGE.to_string()));
        assert!(!path.exists());
    }

    #[test]
    fn xlsx_export_writes_a_workbook_file() {
        /*
         * XLSX is a zipped workbook format. Checking for the ZIP signature is
         * enough here to verify that rust_xlsxwriter produced a real workbook
         * container without adding a second Excel reader dependency.
         */
        let path = unique_temp_path("xlsx");
        export_query_result_to_xlsx(&path, &sample_query_result())
            .expect("XLSX export should write a workbook file.");

        let bytes = std::fs::read(&path).expect("XLSX export file should be readable.");
        let _ = std::fs::remove_file(&path);

        assert!(
            bytes.starts_with(b"PK"),
            "XLSX files should be ZIP containers starting with the PK signature."
        );
    }

    #[test]
    fn xlsx_export_writes_multi_query_workbook_file() {
        /*
         * Multi-query reports use Excel as the full-fidelity export format.
         * This verifies the multi-sheet writer path can accept multiple query
         * result sets without falling back to the single-result compatibility
         * wrapper.
         */
        let path = unique_temp_path("xlsx");
        let first = sample_query_result();
        let second = sample_query_result();
        let worksheets = vec![
            XlsxWorksheetExport {
                name: String::from("Query 1"),
                query_result: &first,
            },
            XlsxWorksheetExport {
                name: String::from("Query 2"),
                query_result: &second,
            },
        ];

        export_query_results_to_xlsx(&path, &worksheets, crate::export::ExportValues::Raw)
            .expect("XLSX export should write a workbook with multiple worksheets.");

        let bytes = std::fs::read(&path).expect("XLSX export file should be readable.");
        let _ = std::fs::remove_file(&path);

        assert!(
            bytes.starts_with(b"PK"),
            "Multi-sheet XLSX files should still be ZIP containers starting with the PK signature."
        );
    }

    #[test]
    fn xlsx_sheet_name_sanitizer_removes_excel_reserved_characters() {
        /*
         * Query names are controlled by the report author, but Excel worksheet
         * names reject several punctuation characters. Sanitizing here keeps
         * export behavior deterministic instead of failing late in the writer.
         */
        assert_eq!(
            excel_safe_sheet_name("Sales/Returns:*?[]"),
            "Sales Returns",
            "Excel-reserved worksheet characters should be replaced."
        );
    }

    #[test]
    fn xlsx_sheet_name_generator_suffixes_duplicates() {
        /*
         * Akhsia blocks duplicate query names in the editor, but legacy or
         * externally-edited files can still contain them. XLSX export should
         * preserve every query by creating unique worksheet names.
         */
        let first = sample_query_result();
        let second = sample_query_result();
        let worksheets = vec![
            XlsxWorksheetExport {
                name: String::from("Query"),
                query_result: &first,
            },
            XlsxWorksheetExport {
                name: String::from("Query"),
                query_result: &second,
            },
        ];

        assert_eq!(unique_sheet_name(&worksheets, 0), "Query");
        assert_eq!(unique_sheet_name(&worksheets, 1), "Query (2)");
    }
}
