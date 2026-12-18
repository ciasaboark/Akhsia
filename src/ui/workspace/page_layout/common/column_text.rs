//! The text a page query-table column shows for each cell.
//!
//! This is the Page Layout side of the shared formatting path: the application's default
//! formats plus the column's own data type and format overrides.

use std::borrow::Cow;

use crate::formatting::{ColumnFormatter, DataKind, FormatSettings};
use crate::state::{QueryResult, QueryTableColumnV1, ResultRow};

/// Returns the result column a table column reads, given its position among visible columns.
fn source_index(column: &QueryTableColumnV1, visible_index: usize, result: &QueryResult) -> usize {
    column
        .last_seen_index
        .filter(|index| *index < result.columns.len())
        .unwrap_or(visible_index)
}

/// Resolves the formatter for one table column against the whole result.
///
/// The result is used whole, never one page of it, so a column is formatted the same way on
/// every page.
pub(crate) fn column_formatter(
    app: &FormatSettings,
    column: &QueryTableColumnV1,
    visible_index: usize,
    result: Option<&QueryResult>,
) -> ColumnFormatter {
    let Some(result) = result else {
        return ColumnFormatter::resolve(app, Some(&column.format), DataKind::Unknown, std::iter::empty());
    };
    let index = source_index(column, visible_index, result);
    let kind = result.columns.get(index).map_or(DataKind::Unknown, |info| info.kind);
    let samples = result.rows.iter().filter_map(|row| row.values.get(index)?.text.as_deref());
    ColumnFormatter::resolve(app, Some(&column.format), kind, samples)
}

/// Returns the text shown in one body cell; a row with no value for the column shows nothing.
pub(crate) fn body_cell_text<'a>(
    column: &QueryTableColumnV1,
    visible_index: usize,
    row: &'a ResultRow,
    formatter: &ColumnFormatter,
) -> Cow<'a, str> {
    column
        .last_seen_index
        .and_then(|index| row.values.get(index))
        .or_else(|| row.values.get(visible_index))
        .map_or(Cow::Borrowed(""), |cell| formatter.text(cell.text.as_deref()))
}
