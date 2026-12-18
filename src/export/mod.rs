//! Export pipeline modules for writing report results to external formats.

pub(crate) mod csv;
pub(crate) mod dialog;
pub(crate) mod format;
pub(crate) mod pdf;
pub(crate) mod progress;
pub(crate) mod xlsx;

pub(crate) use csv::CsvExportOptions;

use crate::formatting::{ColumnFormatter, FormatSettings};
use crate::state::QueryResult;

/// Which values an export writes.
#[derive(Clone, Copy, Debug)]
pub(crate) enum ExportValues<'a> {
    /// The values as the table shows them, using the application's default formats.
    Formatted(&'a FormatSettings),
    /// The values exactly as the query returned them.
    Raw,
}

impl ExportValues<'_> {
    /// One formatter per column of the result; empty when raw values are written.
    pub(crate) fn formatters(&self, result: &QueryResult) -> Vec<ColumnFormatter> {
        match self {
            Self::Formatted(settings) => result.column_formatters(settings),
            Self::Raw => Vec::new(),
        }
    }
}
