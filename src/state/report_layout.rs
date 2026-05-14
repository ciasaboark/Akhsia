use serde::{Deserialize, Serialize};

/// Identifies which renderer should present one report inside the workspace.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum ReportLayout {
    /// Shows the report as one scrollable spreadsheet-style data table.
    Table,
    /// Shows the report in a print/page-oriented layout.
    Page,
}

impl Default for ReportLayout {
    fn default() -> Self {
        Self::Table
    }
}
