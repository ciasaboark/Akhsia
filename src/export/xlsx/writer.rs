use std::path::Path;

use crate::state::QueryResult;

/// Writes one query result as an Excel workbook to the supplied path.
pub(crate) fn export_query_result_to_xlsx(
    path: &Path,
    query_result: &QueryResult,
) -> Result<(), String> {
    let mut workbook = rust_xlsxwriter::Workbook::new();
    let worksheet = workbook.add_worksheet();

    for (column_index, column) in query_result.columns.iter().enumerate() {
        worksheet
            .write_string(0, column_index as u16, &column.name)
            .map_err(|error| format!("Unable to write XLSX header: {error}"))?;
    }

    for (row_index, row) in query_result.rows.iter().enumerate() {
        let worksheet_row = (row_index + 1) as u32;
        for (column_index, value) in row.values.iter().enumerate() {
            worksheet
                .write_string(worksheet_row, column_index as u16, value.text_or_null())
                .map_err(|error| format!("Unable to write XLSX cell: {error}"))?;
        }
    }

    workbook
        .save(path)
        .map_err(|error| format!("Unable to write XLSX export {}: {error}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::export_query_result_to_xlsx;
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    /// Builds a small representative query result for export tests.
    fn sample_query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn {
                    name: String::from("id"),
                },
                ResultColumn {
                    name: String::from("name"),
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
                        ResultCell::value(String::from("bravo")),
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
}
