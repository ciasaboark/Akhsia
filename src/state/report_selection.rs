use std::collections::BTreeSet;

use super::QueryResult;

/// Identifies one report element that may participate in formatting,
/// multi-selection, and clipboard workflows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReportSelection {
    /// Every data cell in the rendered report output.
    All,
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

/// Describes how a pointer interaction should alter the current table selection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum TableSelectionMode {
    /// Replace the current selection with the clicked target.
    Replace,
    /// Toggle the clicked target while preserving other selected targets.
    Toggle,
    /// Extend selection from the previous anchor to the clicked target.
    Extend,
}

/// Applies one table selection interaction to the existing selected elements.
pub(crate) fn apply_table_selection(
    current_selection: &[ReportSelection],
    anchor: Option<&ReportSelection>,
    target: ReportSelection,
    mode: TableSelectionMode,
) -> Vec<ReportSelection> {
    match mode {
        TableSelectionMode::Replace => vec![target],
        TableSelectionMode::Toggle => toggle_selection(current_selection, target),
        TableSelectionMode::Extend => extend_selection(current_selection, anchor, target),
    }
}

/// Serializes selected report cells into tab-and-newline-delimited clipboard text.
pub(crate) fn selection_to_clipboard_text(
    query_result: &QueryResult,
    selection: &[ReportSelection],
) -> Option<String> {
    let cells = selected_cells(query_result, selection);
    if cells.is_empty() {
        return None;
    }

    let mut output = String::new();
    let mut current_row = None;
    let mut first_cell_in_row = true;

    for (row, column) in cells {
        if current_row != Some(row) {
            if current_row.is_some() {
                output.push('\n');
            }
            current_row = Some(row);
            first_cell_in_row = true;
        }

        if !first_cell_in_row {
            output.push('\t');
        }
        first_cell_in_row = false;

        if let Some(value) = query_result
            .rows
            .get(row)
            .and_then(|result_row| result_row.values.get(column))
        {
            output.push_str(value.text_or_null());
        }
    }

    Some(output)
}

/// Returns whether one data cell is selected by any selected row, column, or cell.
pub(crate) fn data_cell_is_selected(
    selection: &[ReportSelection],
    row: usize,
    column: usize,
) -> bool {
    selection.iter().any(|selected| match selected {
        ReportSelection::All => true,
        ReportSelection::DataCell {
            row: selected_row,
            column: selected_column,
        } => *selected_row == row && *selected_column == column,
        ReportSelection::Row { row: selected_row } => *selected_row == row,
        ReportSelection::Column {
            column: selected_column,
        } => *selected_column == column,
        ReportSelection::HeaderCell { .. } => false,
    })
}

/// Returns whether one whole row is selected.
pub(crate) fn row_is_selected(selection: &[ReportSelection], row: usize) -> bool {
    selection.iter().any(|selected| {
        matches!(selected, ReportSelection::All)
            || matches!(selected, ReportSelection::Row { row: selected_row } if *selected_row == row)
    })
}

/// Returns whether one whole column is selected.
pub(crate) fn column_is_selected(selection: &[ReportSelection], column: usize) -> bool {
    selection.iter().any(|selected| {
        matches!(selected, ReportSelection::All)
            || matches!(selected, ReportSelection::Column { column: selected_column } if *selected_column == column)
    })
}

/// Toggles one selected target while preserving the rest of the selection.
fn toggle_selection(
    current_selection: &[ReportSelection],
    target: ReportSelection,
) -> Vec<ReportSelection> {
    let mut next_selection = current_selection.to_vec();
    if let Some(index) = next_selection
        .iter()
        .position(|selected| selected == &target)
    {
        next_selection.remove(index);
    } else {
        next_selection.push(target);
    }
    next_selection
}

/// Extends one selection from a same-kind anchor to the target.
fn extend_selection(
    current_selection: &[ReportSelection],
    anchor: Option<&ReportSelection>,
    target: ReportSelection,
) -> Vec<ReportSelection> {
    let Some(anchor) = anchor else {
        return vec![target];
    };

    match (anchor, &target) {
        (_, ReportSelection::All) | (ReportSelection::All, _) => vec![target],
        (ReportSelection::Row { row: start }, ReportSelection::Row { row: end }) => {
            range_inclusive(*start, *end)
                .into_iter()
                .map(|row| ReportSelection::Row { row })
                .collect()
        }
        (ReportSelection::Column { column: start }, ReportSelection::Column { column: end }) => {
            range_inclusive(*start, *end)
                .into_iter()
                .map(|column| ReportSelection::Column { column })
                .collect()
        }
        (
            ReportSelection::DataCell {
                row: start_row,
                column: start_column,
            },
            ReportSelection::DataCell {
                row: end_row,
                column: end_column,
            },
        ) => {
            let mut cells = Vec::new();
            for row in range_inclusive(*start_row, *end_row) {
                for column in range_inclusive(*start_column, *end_column) {
                    cells.push(ReportSelection::DataCell { row, column });
                }
            }
            cells
        }
        _ => {
            /*
             * Mixed-type shift selection is ambiguous. Replace the current
             * selection so users do not accidentally select a huge row/column
             * cross product when switching target types.
             */
            let _ = current_selection;
            vec![target]
        }
    }
}

/// Expands selected rows, columns, and cells into concrete data-cell coordinates.
fn selected_cells(
    query_result: &QueryResult,
    selection: &[ReportSelection],
) -> BTreeSet<(usize, usize)> {
    let mut cells = BTreeSet::new();
    let row_count = query_result.rows.len();
    let column_count = query_result.columns.len();

    for selected in selection {
        match selected {
            ReportSelection::All => {
                for row in 0..row_count {
                    for column in 0..column_count {
                        cells.insert((row, column));
                    }
                }
            }
            ReportSelection::DataCell { row, column } => {
                if *row < row_count && *column < column_count {
                    cells.insert((*row, *column));
                }
            }
            ReportSelection::Row { row } => {
                if *row < row_count {
                    for column in 0..column_count {
                        cells.insert((*row, column));
                    }
                }
            }
            ReportSelection::Column { column } => {
                if *column < column_count {
                    for row in 0..row_count {
                        cells.insert((row, *column));
                    }
                }
            }
            ReportSelection::HeaderCell { .. } => {}
        }
    }

    cells
}

/// Returns all numbers between two endpoints, regardless of ordering.
fn range_inclusive(start: usize, end: usize) -> Vec<usize> {
    if start <= end {
        (start..=end).collect()
    } else {
        (end..=start).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::{
        ReportSelection, TableSelectionMode, apply_table_selection, selection_to_clipboard_text,
    };
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    /// Builds a small query result used by copy serialization tests.
    fn query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn {
                    name: String::from("id"),
                },
                ResultColumn {
                    name: String::from("name"),
                },
                ResultColumn {
                    name: String::from("host"),
                },
            ],
            rows: vec![
                ResultRow {
                    values: vec![
                        ResultCell::value(String::from("1")),
                        ResultCell::value(String::from("alpha")),
                        ResultCell::value(String::from("a.local")),
                    ],
                },
                ResultRow {
                    values: vec![
                        ResultCell::value(String::from("2")),
                        ResultCell::value(String::from("beta")),
                        ResultCell::value(String::from("b.local")),
                    ],
                },
            ],
            row_count: 2,
        }
    }

    #[test]
    fn table_selection_toggle_adds_and_removes_targets() {
        /*
         * Ctrl-click should let users add a row/column/cell to the current
         * selection and then remove that exact target with another Ctrl-click.
         */
        let first = ReportSelection::Row { row: 1 };
        let second = ReportSelection::Column { column: 2 };
        let with_two = apply_table_selection(
            &[first.clone()],
            Some(&first),
            second.clone(),
            TableSelectionMode::Toggle,
        );

        assert_eq!(
            with_two,
            vec![first.clone(), second.clone()],
            "Toggle selection should add a target that is not already selected."
        );
        assert_eq!(
            apply_table_selection(&with_two, Some(&first), second, TableSelectionMode::Toggle),
            vec![first],
            "Toggle selection should remove the exact target if it is already selected."
        );
    }

    #[test]
    fn table_selection_shift_extends_same_kind_ranges() {
        /*
         * Shift-click should produce contiguous row/column/cell selections when
         * the anchor and clicked target are the same type.
         */
        let anchor = ReportSelection::Row { row: 1 };

        assert_eq!(
            apply_table_selection(
                &[anchor.clone()],
                Some(&anchor),
                ReportSelection::Row { row: 3 },
                TableSelectionMode::Extend
            ),
            vec![
                ReportSelection::Row { row: 1 },
                ReportSelection::Row { row: 2 },
                ReportSelection::Row { row: 3 },
            ],
            "Shift row selection should include every row between the anchor and target."
        );
    }

    #[test]
    fn selected_rows_copy_as_tab_delimited_lines() {
        /*
         * Copying whole rows should produce spreadsheet-friendly text: tabs
         * between cells, newlines between rows.
         */
        let text = selection_to_clipboard_text(
            &query_result(),
            &[
                ReportSelection::Row { row: 0 },
                ReportSelection::Row { row: 1 },
            ],
        );

        assert_eq!(
            text.as_deref(),
            Some("1\talpha\ta.local\n2\tbeta\tb.local"),
            "Whole selected rows should copy all visible columns."
        );
    }

    #[test]
    fn selected_column_copies_one_value_per_line() {
        /*
         * A single selected column should be convenient to paste into tools that
         * expect one value per line.
         */
        let text =
            selection_to_clipboard_text(&query_result(), &[ReportSelection::Column { column: 1 }]);

        assert_eq!(
            text.as_deref(),
            Some("alpha\nbeta"),
            "Whole selected columns should copy values down the result set."
        );
    }

    #[test]
    fn select_all_copies_every_data_cell() {
        /*
         * The table corner cell and Ctrl+A use a compact all-selection marker.
         * Clipboard export still needs to expand that marker deterministically
         * into row-major data cells so pasted text has the same shape as the
         * result set.
         */
        let text = selection_to_clipboard_text(&query_result(), &[ReportSelection::All]);

        assert_eq!(
            text.as_deref(),
            Some("1\talpha\ta.local\n2\tbeta\tb.local"),
            "Select-all should copy every data row and column in row-major order."
        );
    }
}
