//! XLSX export path.

pub(crate) mod writer;

pub(crate) use writer::{XlsxWorksheetExport, export_query_results_to_xlsx, export_query_results_to_xlsx_with_progress};
