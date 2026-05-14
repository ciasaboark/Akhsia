/// Identifies one report element that may eventually participate in formatting
/// and multi-selection workflows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReportSelection {
    /// One header cell in the rendered report output.
    HeaderCell {
        /// Zero-based header row index.
        row: usize,
        /// Zero-based column index.
        column: usize,
    },
    /// One data cell in the rendered report output.
    DataCell {
        /// Zero-based row index.
        row: usize,
        /// Zero-based column index.
        column: usize,
    },
    /// One whole row in the rendered report output.
    Row {
        /// Zero-based row index.
        row: usize,
    },
    /// One whole column in the rendered report output.
    Column {
        /// Zero-based column index.
        column: usize,
    },
}
