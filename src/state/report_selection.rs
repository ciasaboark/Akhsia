use std::collections::{BTreeSet, HashSet};

use super::QueryResult;
use crate::formatting::ColumnFormatter;

/// Identifies one report element that may participate in formatting,
/// multi-selection, and clipboard workflows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum ReportSelection {
    /// Every data cell in the rendered report output.
    All,
    /// Every header and data cell in the rendered report output.
    AllWithHeaders,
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
///
/// `formatters` holds one formatter per result column and gives the values as the table shows
/// them; with none, the raw values are used.
pub(crate) fn selection_to_clipboard_text(
    query_result: &QueryResult,
    selection: &[ReportSelection],
    formatters: &[ColumnFormatter],
) -> Option<String> {
    if selection
        .iter()
        .any(|selected| matches!(selected, ReportSelection::AllWithHeaders))
    {
        return all_with_headers_to_clipboard_text(query_result, formatters);
    }

    let header_cells = selected_header_cells(query_result, selection);
    let cells = selected_cells(query_result, selection);
    if header_cells.is_empty() && cells.is_empty() {
        return None;
    }

    let mut output = String::new();
    if !header_cells.is_empty() {
        output.push_str(&header_cells.join("\t"));
    }

    if !header_cells.is_empty() && !cells.is_empty() {
        output.push('\n');
    }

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
            output.push_str(&value.display_text(formatters, column));
        }
    }

    Some(output)
}

/// Builds clipboard text a few rows at a time, so a big copy can show its progress and be
/// cancelled. The text matches `selection_to_clipboard_text`.
pub(crate) struct ClipboardCopyJob {
    header_line: String,
    cells: HashSet<(usize, usize)>,
    /// Selections that cover whole rows or columns.
    wide: Vec<ReportSelection>,
    /// The rows to visit, in order.
    rows: Vec<usize>,
    next: usize,
    column_count: usize,
    body: String,
    wrote_row: bool,
    /// Keep the table's shape: a column that was skipped over leaves an empty field, so a tab,
    /// between the selected ones. Counting starts at the leftmost selected column.
    keep_layout: bool,
    first_column: usize,
    /// One formatter per result column; empty when the raw values are copied.
    formatters: Vec<ColumnFormatter>,
}

/// What a copy puts on the clipboard.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CopyKind {
    /// The values as the table shows them, one line per row that has a selected cell.
    Plain,
    /// The values as the table shows them, keeping the table's shape: a column skipped over
    /// leaves an empty field.
    WithFormatting,
    /// The raw, unformatted values, keeping the table's shape like `WithFormatting`.
    RawValues,
}


impl ClipboardCopyJob {
    /// Returns a job for the selection, or `None` when nothing could be copied.
    ///
    /// `formatters` holds one formatter per result column; they are used unless the raw values
    /// are copied.
    pub(crate) fn new(
        query_result: &QueryResult,
        selection: &[ReportSelection],
        kind: CopyKind,
        formatters: &[ColumnFormatter],
    ) -> Option<Self> {
        let formatters = if kind == CopyKind::RawValues { Vec::new() } else { formatters.to_vec() };
        Self::build(query_result, selection, kind != CopyKind::Plain, formatters)
    }

    fn build(
        query_result: &QueryResult,
        selection: &[ReportSelection],
        keep_layout: bool,
        formatters: Vec<ColumnFormatter>,
    ) -> Option<Self> {
        let column_count = query_result.columns.len();
        let row_count = query_result.rows.len();
        let everything = selection.iter().any(|item| matches!(item, ReportSelection::AllWithHeaders));
        let mut header_columns: BTreeSet<usize> = BTreeSet::new();
        if everything {
            if column_count == 0 {
                return None;
            }
            header_columns.extend(0..column_count);
        } else {
            header_columns.extend(selected_header_columns(query_result, selection));
        }
        let header_name = |column: usize| query_result.columns.get(column).map_or("", |info| info.name.as_str());
        let mut cells = HashSet::new();
        let mut wide = Vec::new();
        for item in selection {
            match item {
                ReportSelection::All | ReportSelection::AllWithHeaders => wide.push(ReportSelection::All),
                ReportSelection::Row { row } if *row < row_count => wide.push(item.clone()),
                ReportSelection::Column { column } if *column < column_count => wide.push(item.clone()),
                ReportSelection::DataCell { row, column } if *row < row_count && *column < column_count => {
                    cells.insert((*row, *column));
                }
                _ => {}
            }
        }
        let rows: Vec<usize> = if wide.is_empty() {
            cells.iter().map(|(row, _)| *row).collect::<BTreeSet<_>>().into_iter().collect()
        } else {
            (0..row_count).collect()
        };
        // The leftmost column anything is selected in; whole rows and the whole table start at 0.
        let first_column = {
            let mut first = header_columns.iter().next().copied();
            let mut note = |column: usize| first = Some(first.map_or(column, |known| known.min(column)));
            for (_, column) in &cells {
                note(*column);
            }
            for item in &wide {
                match item {
                    ReportSelection::Column { column } => note(*column),
                    _ => note(0),
                }
            }
            first.unwrap_or(0)
        };
        let header_line = match (keep_layout, header_columns.iter().next_back()) {
            (_, None) => String::new(),
            (true, Some(last)) => (first_column..=*last)
                .map(|column| if header_columns.contains(&column) { header_name(column) } else { "" })
                .collect::<Vec<_>>()
                .join("\t"),
            (false, Some(_)) => header_columns.iter().map(|column| header_name(*column)).collect::<Vec<_>>().join("\t"),
        };
        Some(Self { header_line, cells, wide, rows, next: 0, column_count, body: String::new(), wrote_row: false, keep_layout, first_column, formatters })
    }

    fn is_selected(&self, row: usize, column: usize) -> bool {
        self.cells.contains(&(row, column))
            || self.wide.iter().any(|item| match item {
                ReportSelection::All => true,
                ReportSelection::Row { row: selected } => *selected == row,
                ReportSelection::Column { column: selected } => *selected == column,
                _ => false,
            })
    }

    /// Returns how many rows there are to visit.
    pub(crate) fn total_rows(&self) -> usize {
        self.rows.len()
    }

    /// Returns how many rows have been visited.
    pub(crate) fn done_rows(&self) -> usize {
        self.next
    }

    /// Visits up to `max_rows` more rows; returns true once every row has been visited.
    pub(crate) fn step(&mut self, query_result: &QueryResult, max_rows: usize) -> bool {
        let end = self.next.saturating_add(max_rows).min(self.rows.len());
        for index in self.next..end {
            let row = self.rows[index];
            let mut first = true;
            // A layout-keeping copy runs from the leftmost selected column to the last one in this row.
            let (from, to) = if self.keep_layout {
                let last = (self.first_column..self.column_count).rev().find(|column| self.is_selected(row, *column));
                match last {
                    Some(last) => (self.first_column, last + 1),
                    None => continue,
                }
            } else {
                (0, self.column_count)
            };
            for column in from..to {
                let selected = self.is_selected(row, column);
                if !selected && !self.keep_layout {
                    continue;
                }
                if first {
                    if self.wrote_row {
                        self.body.push('\n');
                    }
                    self.wrote_row = true;
                    first = false;
                } else {
                    self.body.push('\t');
                }
                if !selected {
                    continue;
                }
                if let Some(value) = query_result.rows.get(row).and_then(|result_row| result_row.values.get(column)) {
                    self.body.push_str(&value.display_text(&self.formatters, column));
                }
            }
        }
        self.next = end;
        end >= self.rows.len()
    }

    /// Returns the finished text, or `None` when nothing was selected.
    pub(crate) fn finish(mut self) -> Option<String> {
        self.take_text()
    }

    /// Returns the finished text, leaving the job empty.
    pub(crate) fn take_text(&mut self) -> Option<String> {
        if self.header_line.is_empty() && self.body.is_empty() && !self.wrote_row {
            return None;
        }
        let mut output = std::mem::take(&mut self.header_line);
        if !output.is_empty() && !self.body.is_empty() {
            output.push('\n');
        }
        output.push_str(&std::mem::take(&mut self.body));
        Some(output)
    }
}

/// Returns whether one data cell is selected by any selected row, column, or cell.
pub(crate) fn data_cell_is_selected(
    selection: &[ReportSelection],
    row: usize,
    column: usize,
) -> bool {
    selection.iter().any(|selected| match selected {
        ReportSelection::All | ReportSelection::AllWithHeaders => true,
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
        matches!(
            selected,
            ReportSelection::All | ReportSelection::AllWithHeaders
        ) || matches!(selected, ReportSelection::Row { row: selected_row } if *selected_row == row)
    })
}

/// Returns whether one whole column is selected.
pub(crate) fn column_is_selected(selection: &[ReportSelection], column: usize) -> bool {
    selection.iter().any(|selected| {
        matches!(selected, ReportSelection::All | ReportSelection::AllWithHeaders)
            || matches!(selected, ReportSelection::Column { column: selected_column } if *selected_column == column)
    })
}

/// Returns whether one header cell is selected.
pub(crate) fn header_cell_is_selected(
    selection: &[ReportSelection],
    row: usize,
    column: usize,
) -> bool {
    selection.iter().any(|selected| match selected {
        ReportSelection::AllWithHeaders => true,
        ReportSelection::HeaderCell {
            row: selected_row,
            column: selected_column,
        } => *selected_row == row && *selected_column == column,
        _ => false,
    })
}

/// Returns the next select-all target for repeated select-all actions.
pub(crate) fn next_select_all_target(current_selection: &[ReportSelection]) -> ReportSelection {
    if current_selection
        .iter()
        .any(|selected| matches!(selected, ReportSelection::All))
    {
        ReportSelection::AllWithHeaders
    } else {
        ReportSelection::All
    }
}

/// Returns the next selection state for repeated clicks on one column gutter.
pub(crate) fn next_column_gutter_selection(
    current_selection: &[ReportSelection],
    column: usize,
) -> Vec<ReportSelection> {
    let column_target = ReportSelection::Column { column };
    let header_target = ReportSelection::HeaderCell { row: 0, column };

    if column_is_selected(current_selection, column)
        && header_cell_is_selected(current_selection, 0, column)
    {
        vec![column_target]
    } else if column_is_selected(current_selection, column) {
        vec![column_target, header_target]
    } else {
        vec![column_target]
    }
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
        (_, ReportSelection::All)
        | (ReportSelection::All, _)
        | (_, ReportSelection::AllWithHeaders)
        | (ReportSelection::AllWithHeaders, _) => vec![target],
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
            ReportSelection::HeaderCell {
                row: start_row,
                column: start_column,
            },
            ReportSelection::HeaderCell {
                row: end_row,
                column: end_column,
            },
        ) if start_row == end_row => range_inclusive(*start_column, *end_column)
            .into_iter()
            .map(|column| ReportSelection::HeaderCell {
                row: *start_row,
                column,
            })
            .collect(),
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
            ReportSelection::AllWithHeaders => {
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

/// Expands selected header cells into ordered header labels for clipboard text.
fn selected_header_cells(query_result: &QueryResult, selection: &[ReportSelection]) -> Vec<String> {
    selected_header_columns(query_result, selection)
        .into_iter()
        .filter_map(|column| query_result.columns.get(column))
        .map(|column| column.name.clone())
        .collect()
}

/// Returns the columns whose header cells are selected.
fn selected_header_columns(query_result: &QueryResult, selection: &[ReportSelection]) -> BTreeSet<usize> {
    selection
        .iter()
        .filter_map(|selected| match selected {
            ReportSelection::HeaderCell { row: 0, column } if *column < query_result.columns.len() => Some(*column),
            _ => None,
        })
        .collect()
}

/// Serializes the complete result, including one header row, for clipboard text.
fn all_with_headers_to_clipboard_text(query_result: &QueryResult, formatters: &[ColumnFormatter]) -> Option<String> {
    if query_result.columns.is_empty() {
        return None;
    }

    let mut output = query_result
        .columns
        .iter()
        .map(|column| column.name.as_str())
        .collect::<Vec<_>>()
        .join("\t");

    if let Some(body_text) = selection_to_clipboard_text(query_result, &[ReportSelection::All], formatters)
        && !body_text.is_empty()
    {
        output.push('\n');
        output.push_str(&body_text);
    }

    Some(output)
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
        ReportSelection, TableSelectionMode, apply_table_selection, next_column_gutter_selection,
        ClipboardCopyJob, CopyKind, next_select_all_target, selection_to_clipboard_text,
    };
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    /// Builds a small query result used by copy serialization tests.
    fn query_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn::new(String::from("id"), None),
                ResultColumn::new(String::from("name"), None),
                ResultColumn::new(String::from("host"), None),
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
            ].into(),
            row_count: 2,
        }
    }

    #[test]
    fn the_copy_job_produces_the_same_text_as_the_direct_copy() {
        use super::ClipboardCopyJob;
        let result = query_result();
        let selections: Vec<Vec<ReportSelection>> = vec![
            vec![ReportSelection::All],
            vec![ReportSelection::AllWithHeaders],
            vec![ReportSelection::Column { column: 1 }],
            vec![ReportSelection::Row { row: 0 }, ReportSelection::DataCell { row: 1, column: 0 }],
            vec![ReportSelection::HeaderCell { row: 0, column: 0 }, ReportSelection::DataCell { row: 1, column: 1 }],
            vec![ReportSelection::DataCell { row: 1, column: 1 }, ReportSelection::DataCell { row: 0, column: 0 }],
            vec![],
        ];
        for selection in selections {
            let via_job = ClipboardCopyJob::new(&result, &selection, CopyKind::Plain, &[]).and_then(|mut job| {
                // One row at a time, as the copy does between screen updates.
                while !job.step(&result, 1) {}
                job.finish()
            });
            assert_eq!(via_job, selection_to_clipboard_text(&result, &selection, &[]), "{selection:?}");
        }
    }

    #[test]
    fn a_formatted_copy_keeps_skipped_columns_as_empty_fields() {
        use super::ClipboardCopyJob;
        let cell = |row: usize, column: usize| ReportSelection::DataCell { row, column };
        let text = |result: &QueryResult, selection: &[ReportSelection]| {
            ClipboardCopyJob::new(result, selection, CopyKind::WithFormatting, &[]).and_then(|mut job| {
                while !job.step(result, 1) {}
                job.finish()
            })
        };
        let grid = |rows: &[[&str; 3]]| QueryResult {
            columns: ["c1", "c2", "c3"].map(|name| ResultColumn::new(name.to_string(), None)).to_vec(),
            rows: rows
                .iter()
                .map(|row| ResultRow { values: row.iter().map(|value| ResultCell::value(value.to_string())).collect() })
                .collect(),
            row_count: rows.len(),
        };
        let result = grid(&[["A1", "A2", "A3"], ["B1", "B2", "B3"], ["C1", "C2", "C3"], ["D1", "D2", "D3"]]);

        // A1, A3, C2, D2 and D3: rows without a selected cell are left out.
        let selection = [cell(0, 0), cell(0, 2), cell(2, 1), cell(3, 1), cell(3, 2)];
        assert_eq!(text(&result, &selection).as_deref(), Some("A1\t\tA3\n\tC2\n\tD2\tD3"));

        // Counting starts at the leftmost selected column, not at the first column of the table.
        let selection = [cell(0, 1), cell(1, 2)];
        assert_eq!(text(&result, &selection).as_deref(), Some("A2\n\tB3"));

        // Header cells follow the same rules.
        let selection = [ReportSelection::HeaderCell { row: 0, column: 2 }, cell(1, 1)];
        assert_eq!(text(&result, &selection).as_deref(), Some("\tc3\nB2"));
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
            &[],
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
            selection_to_clipboard_text(&query_result(), &[ReportSelection::Column { column: 1 }], &[]);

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
        let text = selection_to_clipboard_text(&query_result(), &[ReportSelection::All], &[]);

        assert_eq!(
            text.as_deref(),
            Some("1\talpha\ta.local\n2\tbeta\tb.local"),
            "Select-all should copy every data row and column in row-major order."
        );
    }

    #[test]
    fn select_all_action_toggles_between_body_only_and_header_inclusive_targets() {
        /*
         * The top-left table corner behaves like a lightweight cycle instead
         * of a plain replacement click. The first click selects only body data
         * cells, matching the historical behavior. The second click expands
         * that state to include the header row, and later clicks toggle back.
         */
        assert_eq!(
            next_select_all_target(&[]),
            ReportSelection::All,
            "A fresh corner click should select every body cell."
        );
        assert_eq!(
            next_select_all_target(&[ReportSelection::All]),
            ReportSelection::AllWithHeaders,
            "Clicking the corner again should expand selection to include headers."
        );
        assert_eq!(
            next_select_all_target(&[ReportSelection::AllWithHeaders]),
            ReportSelection::All,
            "Clicking after the header-inclusive state should return to body-only selection."
        );
    }

    #[test]
    fn select_all_with_headers_copies_header_row_before_data_rows() {
        /*
         * Header-inclusive select-all should be useful for spreadsheet paste
         * workflows. The copied text must include the query field names as the
         * first tab-delimited row, followed by the same body rows copied by the
         * normal select-all marker.
         */
        let text = selection_to_clipboard_text(&query_result(), &[ReportSelection::AllWithHeaders], &[]);

        assert_eq!(
            text.as_deref(),
            Some("id\tname\thost\n1\talpha\ta.local\n2\tbeta\tb.local"),
            "Header-inclusive select-all should copy one header row followed by all data rows."
        );
    }

    #[test]
    fn column_gutter_selection_toggles_header_for_the_selected_column() {
        /*
         * Repeated clicks in a header gutter should cycle one column between
         * body-only and body-plus-header selection. This mirrors whole-table
         * select-all without requiring the user to separately Ctrl-click the
         * header cell for the common case.
         */
        assert_eq!(
            next_column_gutter_selection(&[], 1),
            vec![ReportSelection::Column { column: 1 }],
            "The first gutter click should select the column body cells."
        );
        assert_eq!(
            next_column_gutter_selection(&[ReportSelection::Column { column: 1 }], 1),
            vec![
                ReportSelection::Column { column: 1 },
                ReportSelection::HeaderCell { row: 0, column: 1 },
            ],
            "The second gutter click should add the header cell for that column."
        );
        assert_eq!(
            next_column_gutter_selection(
                &[
                    ReportSelection::Column { column: 1 },
                    ReportSelection::HeaderCell { row: 0, column: 1 },
                ],
                1,
            ),
            vec![ReportSelection::Column { column: 1 }],
            "A later gutter click should return to body-only column selection."
        );
    }

    #[test]
    fn header_cell_shift_selection_extends_across_header_columns() {
        /*
         * Header cells are now independently selectable, so Shift-click needs
         * to behave like cells and columns: same-kind anchors produce a
         * contiguous header range instead of falling back to replacement.
         */
        let anchor = ReportSelection::HeaderCell { row: 0, column: 0 };

        assert_eq!(
            apply_table_selection(
                &[anchor.clone()],
                Some(&anchor),
                ReportSelection::HeaderCell { row: 0, column: 2 },
                TableSelectionMode::Extend,
            ),
            vec![
                ReportSelection::HeaderCell { row: 0, column: 0 },
                ReportSelection::HeaderCell { row: 0, column: 1 },
                ReportSelection::HeaderCell { row: 0, column: 2 },
            ],
            "Shift header selection should include every header cell between the anchor and target."
        );
    }
    /// Builds a two-column result whose first column is a number shown with two decimals.
    fn money_fixture() -> (QueryResult, Vec<crate::formatting::ColumnFormatter>) {
        use crate::formatting::{ColumnFormatter, DataKind, FormatSettings, NumberFormat, NumberMode};
        let result = QueryResult {
            columns: vec![ResultColumn::new("amount".to_string(), None), ResultColumn::new("note".to_string(), None)],
            rows: vec![
                ResultRow { values: vec![ResultCell::value("5".into()), ResultCell::value("x".into())] },
                ResultRow { values: vec![ResultCell::null(), ResultCell::value("y".into())] },
            ].into(),
            row_count: 2,
        };
        let settings = FormatSettings {
            numbers: NumberFormat { mode: NumberMode::Number, template: "0.00".into(), currency: "USD".into(), ..NumberFormat::default() },
            null_display: crate::app_settings::NullDisplayMode::Blank,
            ..FormatSettings::default()
        };
        let formatters = (0..2)
            .map(|index| {
                let samples = result.rows.iter().filter_map(|row| row.values[index].text.as_deref());
                ColumnFormatter::resolve(&settings, None, DataKind::Unknown, samples)
            })
            .collect();
        (result, formatters)
    }

    #[test]
    fn plain_copy_writes_the_values_as_the_table_shows_them() {
        let (result, formatters) = money_fixture();
        let text = selection_to_clipboard_text(&result, &[ReportSelection::All], &formatters);
        assert_eq!(text.as_deref(), Some("5.00\tx\n\ty"), "blank nulls stay blank");
        let via_job = ClipboardCopyJob::new(&result, &[ReportSelection::All], CopyKind::Plain, &formatters)
            .and_then(|mut job| {
                while !job.step(&result, 1) {}
                job.finish()
            });
        assert_eq!(via_job.as_deref(), text.as_deref());
    }

    #[test]
    fn raw_copy_ignores_formatting_but_keeps_the_layout_of_a_formatted_copy() {
        let (result, formatters) = money_fixture();
        let cell = |row: usize, column: usize| ReportSelection::DataCell { row, column };
        let run = |kind| {
            ClipboardCopyJob::new(&result, &[cell(0, 0), cell(1, 1)], kind, &formatters).and_then(|mut job| {
                while !job.step(&result, 1) {}
                job.finish()
            })
        };
        assert_eq!(run(CopyKind::WithFormatting).as_deref(), Some("5.00\n\ty"));
        assert_eq!(run(CopyKind::RawValues).as_deref(), Some("5\n\ty"));
        let raw_with_null = ClipboardCopyJob::new(&result, &[cell(1, 0)], CopyKind::RawValues, &formatters)
            .and_then(|mut job| {
                while !job.step(&result, 1) {}
                job.finish()
            });
        assert_eq!(raw_with_null.as_deref(), Some("NULL"), "raw copy keeps the original null text");
    }
}
