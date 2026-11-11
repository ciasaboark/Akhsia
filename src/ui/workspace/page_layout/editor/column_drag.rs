//! Drag-and-drop reordering of query-table columns by their header cells.

use relm4::gtk;
use crate::state::{PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableFrameObjectV1};
use crate::ui::workspace::page_layout::editor::interaction::rect_to_points;

/// Where a dragged column would land.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColumnDropIndicator {
    /// Editor page the indicator is drawn on.
    pub(crate) page_index: usize,
    /// Page-local x position of the insertion line, in points.
    pub(crate) x: f64,
    /// Page-local top of the line, in points.
    pub(crate) y: f64,
    /// Height of the line, in points.
    pub(crate) height: f64,
}

/// A column picked up by its header and being dragged: drawn as a half-transparent copy that
/// follows the pointer, so it is clear a column and not the whole table is moving.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ColumnGhost {
    /// The table the column belongs to.
    pub(crate) object_id: String,
    /// Editor page the column was picked up from.
    pub(crate) source_page: usize,
    /// Left and right edge of the column on that page, in points.
    pub(crate) source_left: f64,
    pub(crate) source_right: f64,
    /// Editor page under the pointer.
    pub(crate) page_index: usize,
    /// Page-local left edge of the copy, in points.
    pub(crate) left: f64,
}

/// Returns how tall a dragged column is, for its copy and for the drop line: the header and every row the column has on
/// its page, so the copy is as tall as the real column.
pub(crate) fn ghost_height(table: &QueryTableFrameObjectV1, table_height: f64, rows_on_page: usize) -> f64 {
    (table.table.header_height + rows_on_page as f64 * table.table.row_height).min(table_height)
}

/// Returns how many body rows the table shows on editor page `page_index`.
pub(crate) fn rows_on_page(
    table: &QueryTableFrameObjectV1,
    table_width: f64,
    table_height: f64,
    result: Option<&crate::state::QueryResult>,
    page_index: usize,
) -> usize {
    use crate::ui::workspace::page_layout::common::query_table::{
        ColumnFit, paginate_query_table_columns_fit, query_table_rows_for_page_slice,
    };
    let Some(result) = result else { return 0 };
    let fit = ColumnFit::from_table(&table.table);
    let column_pages = paginate_query_table_columns_fit(&table.table.columns, table_width, fit).len().max(1);
    query_table_rows_for_page_slice(&result.rows, fit.rows_height(table_height), page_index / column_pages).len()
}

/// A column header located under a point on one editor page.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct ColumnHit {
    /// Index into the table's full column list.
    pub(crate) column_index: usize,
    /// Left edge on the page, in points.
    pub(crate) left: f64,
    /// Right edge on the page, in points.
    pub(crate) right: f64,
}

/// Returns every visible column on one editor page with its horizontal extent.
pub(crate) fn column_spans(
    object_rect_x: f64,
    object_width: f64,
    table: &QueryTableFrameObjectV1,
    page_index: usize,
) -> Vec<ColumnHit> {
    use crate::ui::workspace::page_layout::common::query_table::{
        ColumnFit, MIN_COLUMN_WIDTH_POINTS, paginate_query_table_columns_fit,
    };
    let fit = ColumnFit::from_table(&table.table);
    let slices = paginate_query_table_columns_fit(&table.table.columns, object_width, fit);
    let Some(slice) = slices.get(page_index) else {
        return Vec::new();
    };
    let usable = (object_width - fit.fixed).max(1.0);
    let mut left = object_rect_x + fit.fixed / 2.0;
    let mut spans = Vec::new();
    for column in slice {
        let width = column.width.max(MIN_COLUMN_WIDTH_POINTS).min(usable);
        let right = left + width;
        if let Some(column_index) = table
            .table
            .columns
            .iter()
            .position(|candidate| std::ptr::eq(candidate, *column))
        {
            spans.push(ColumnHit { column_index, left, right });
        }
        left = right + fit.per_column;
    }
    spans
}

/// Returns the column of `table` whose cell is at page-local x on editor page `page_index`.
pub(crate) fn column_at(
    object_rect_x: f64,
    object_width: f64,
    table: &QueryTableFrameObjectV1,
    page_index: usize,
    page_x: f64,
) -> Option<ColumnHit> {
    let spans = column_spans(object_rect_x, object_width, table, page_index);
    let last = spans.len().checked_sub(1)?;
    spans
        .iter()
        .enumerate()
        .find(|(position, span)| page_x >= span.left && (page_x < span.right || (*position == last && page_x <= span.right)))
        .map(|(_, span)| *span)
}

/// Returns true when a page-local y is inside the table's header band.
pub(crate) fn in_header_band(object_top: f64, page_y: f64, header_height: f64) -> bool {
    page_y >= object_top && page_y <= object_top + header_height
}

/// Which cells of a table are selected in the editor.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct SelectedCells {
    /// The table object that owns the cells.
    pub(crate) object_id: String,
    /// Columns whose header cells are selected (indexes into the table's column list).
    pub(crate) headers: Vec<usize>,
    /// Columns whose data cells are selected.
    pub(crate) bodies: Vec<usize>,
}

impl SelectedCells {
    /// The two groups with their header flag, in drawing order.
    pub(crate) fn groups(&self) -> [(bool, &Vec<usize>); 2] {
        [(true, &self.headers), (false, &self.bodies)]
    }
}

/// A resize handle on a selected cell.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum CellHandleKind {
    /// Right edge: changes the column width, pushing later columns out.
    Right,
    /// Left edge: takes width from the column on its left.
    Left,
    /// Bottom edge of a header: changes the height of every header.
    Bottom,
    /// Bottom edge of the first body row: changes the height of every body row.
    RowBottom,
}

/// One handle hit: which column and which edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct CellHandleHit {
    pub(crate) column_index: usize,
    pub(crate) kind: CellHandleKind,
}

/// Returns the handle centers for one selected cell: (kind, x, y) in page coordinates.
fn handle_centers(
    span: &ColumnHit,
    first_on_page: bool,
    header: bool,
    top: f64,
    header_height: f64,
    row_height: f64,
    object_height: f64,
) -> Vec<(CellHandleKind, f64, f64)> {
    let (cell_top, cell_height) = if header {
        (top, header_height)
    } else {
        (top + header_height, (object_height - header_height).max(1.0))
    };
    let mid_y = cell_top + cell_height / 2.0;
    let mut handles = vec![(CellHandleKind::Right, span.right, mid_y)];
    if !first_on_page {
        handles.push((CellHandleKind::Left, span.left, mid_y));
    }
    if header {
        handles.push((CellHandleKind::Bottom, (span.left + span.right) / 2.0, cell_top + cell_height));
    } else if row_height < cell_height {
        handles.push((CellHandleKind::RowBottom, (span.left + span.right) / 2.0, cell_top + row_height));
    }
    handles
}

/// Finds the resize handle under a page-local point on a selected cell.
pub(crate) fn cell_handle_at(
    object: &PageObjectV1,
    cells: &SelectedCells,
    page_index: usize,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<CellHandleHit> {
    let (x, y, width, table) = table_geometry(object)?;
    let height = length_to_points_f(object.top_left_rect().height);
    let spans = column_spans(x, width, table, page_index);
    let reach = 7.0 / zoom;
    for (is_header, columns) in cells.groups() {
        for (position, span) in spans.iter().enumerate() {
            if !columns.contains(&span.column_index) {
                continue;
            }
            for (kind, hx, hy) in handle_centers(span, position == 0, is_header, y, table.table.header_height, table.table.row_height, height) {
                if (page_x - hx).abs() <= reach && (page_y - hy).abs() <= reach.max(10.0 / zoom) {
                    return Some(CellHandleHit { column_index: span.column_index, kind });
                }
            }
        }
    }
    None
}

/// Converts a layout length to points.
fn length_to_points_f(length: crate::state::LengthV1) -> f64 {
    crate::state::length_to_points(length)
}

/// Draws the selected cells' outlines and resize handles on one editor page.
pub(crate) fn draw_cell_selection(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    cells: &SelectedCells,
    page_index: usize,
    zoom: f64,
) {
    let Some((x, y, width, table)) = table_geometry(object) else {
        return;
    };
    let height = length_to_points_f(object.top_left_rect().height);
    let header_height = table.table.header_height;
    let handle = 8.0 / zoom;
    let spans = column_spans(x, width, table, page_index);
    for (is_header, columns) in cells.groups() {
        for (position, span) in spans.iter().enumerate() {
            if !columns.contains(&span.column_index) {
                continue;
            }
            let (cell_top, cell_height) = if is_header {
                (y, header_height)
            } else {
                (y + header_height, (height - header_height).max(1.0))
            };
            context.set_source_rgba(0.10, 0.65, 1.0, 0.16);
            context.rectangle(span.left, cell_top, span.right - span.left, cell_height);
            let _ = context.fill_preserve();
            context.set_source_rgb(0.10, 0.65, 1.0);
            context.set_line_width(2.0 / zoom);
            let _ = context.stroke();
            for (_, hx, hy) in handle_centers(span, position == 0, is_header, y, header_height, table.table.row_height, height) {
                context.set_source_rgb(1.0, 1.0, 1.0);
                context.rectangle(hx - handle / 2.0, hy - handle / 2.0, handle, handle);
                let _ = context.fill_preserve();
                context.set_source_rgb(0.10, 0.65, 1.0);
                context.set_line_width(1.5 / zoom);
                let _ = context.stroke();
            }
        }
    }
}

/// Finds the first visible table's geometry for a selected object.
pub(crate) fn table_geometry(object: &PageObjectV1) -> Option<(f64, f64, f64, &QueryTableFrameObjectV1)> {
    let PageObjectKindV1::QueryTable(table) = &object.kind else {
        return None;
    };
    let rect = rect_to_points(&object.top_left_rect());
    Some((rect.x, rect.y, rect.width, table))
}

/// Moves one column next to another; `after` puts it after the target instead of before.
pub(crate) fn move_column_to(
    columns: &mut Vec<QueryTableColumnV1>,
    source: usize,
    target: usize,
    after: bool,
) {
    if source >= columns.len() || target >= columns.len() || source == target {
        return;
    }
    let column = columns.remove(source);
    let mut insert_at = if source < target { target - 1 } else { target };
    if after {
        insert_at += 1;
    }
    columns.insert(insert_at.min(columns.len()), column);
}

/// Which cell groups a select-all covers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum CellGroups {
    Headers,
    Columns,
    Both,
}

/// Decides what Ctrl+A selects next in a table.
///
/// `exact` is the group set the current selection already equals (if any), `last` is the result
/// of the previous Ctrl+A (group set and direction), and `fresh` tells which groups are selected
/// otherwise: (headers selected, columns selected). Presses cycle Headers -> Columns -> Both, or
/// Headers -> Both -> Columns when the sequence started from a header cell.
pub(crate) fn next_select_all(
    exact: Option<CellGroups>,
    last: Option<(CellGroups, bool)>,
    fresh: (bool, bool),
) -> (CellGroups, bool) {
    if let (Some(exact), Some((last_mode, reverse))) = (exact, last)
        && exact == last_mode
    {
        let next = match (last_mode, reverse) {
            (CellGroups::Headers, false) => CellGroups::Columns,
            (CellGroups::Columns, false) => CellGroups::Both,
            (CellGroups::Both, false) => CellGroups::Headers,
            (CellGroups::Headers, true) => CellGroups::Both,
            (CellGroups::Both, true) => CellGroups::Columns,
            (CellGroups::Columns, true) => CellGroups::Headers,
        };
        return (next, reverse);
    }
    match fresh {
        (false, true) => (CellGroups::Columns, false),
        (true, false) => (CellGroups::Headers, true),
        _ => (CellGroups::Headers, false),
    }
}

/// What a resize drag changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum ResizeKind {
    /// The column's right edge.
    Right,
    /// The column's left edge; width is taken from or given to the column on the left.
    Left { neighbor: usize },
    /// The shared header height.
    HeaderHeight,
    /// The shared height of every body row.
    RowHeight,
}

/// Bookkeeping for one live resize drag.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ResizeState {
    pub(crate) kind: ResizeKind,
    pub(crate) column: usize,
    pub(crate) original: f64,
    pub(crate) neighbor_original: f64,
    pub(crate) zoom: f64,
    pub(crate) usable_width: f64,
    pub(crate) max_header: f64,
    /// Latest main value (width, or header height).
    pub(crate) latest: f64,
    /// Latest neighbor width for left-edge drags.
    pub(crate) neighbor_latest: f64,
}

/// Computes the new (main, neighbor) values for a drag of `delta` points.
///
/// Columns never drop below the minimum width or exceed the table; header height never drops
/// below its minimum or leaves less than one data row of room.
pub(crate) fn compute_resize(
    kind: ResizeKind,
    original: f64,
    neighbor_original: f64,
    delta: f64,
    usable_width: f64,
    max_header: f64,
) -> (f64, f64) {
    use crate::ui::workspace::page_layout::common::query_table::{
        MIN_COLUMN_WIDTH_POINTS as MIN_W, MIN_HEADER_HEIGHT_POINTS as MIN_H,
    };
    match kind {
        ResizeKind::Right => ((original + delta).clamp(MIN_W, usable_width.max(MIN_W)), neighbor_original),
        ResizeKind::Left { .. } => {
            let lowest = (-(neighbor_original - MIN_W)).max(original - usable_width.max(MIN_W));
            let highest = (original - MIN_W).max(lowest);
            let delta = delta.clamp(lowest, highest);
            (original - delta, neighbor_original + delta)
        }
        ResizeKind::HeaderHeight => ((original + delta).clamp(MIN_H, max_header.max(MIN_H)), neighbor_original),
        ResizeKind::RowHeight => {
            let min = crate::ui::workspace::page_layout::common::query_table::MIN_ROW_HEIGHT_POINTS;
            ((original + delta).clamp(min, max_header.max(min)), neighbor_original)
        }
    }
}

impl ResizeState {
    /// Updates the latest values for a drag offset in screen pixels.
    pub(crate) fn drag_to(&mut self, offset_x: f64, offset_y: f64) {
        let delta = match self.kind {
            ResizeKind::HeaderHeight | ResizeKind::RowHeight => offset_y / self.zoom,
            _ => offset_x / self.zoom,
        };
        let (main, neighbor) = compute_resize(
            self.kind,
            self.original,
            self.neighbor_original,
            delta,
            self.usable_width,
            self.max_header,
        );
        self.latest = main;
        self.neighbor_latest = neighbor;
    }

    /// Writes either the latest or the original values into the table.
    pub(crate) fn write(&self, table: &mut QueryTableFrameObjectV1, latest: bool) {
        let (main, neighbor) = if latest {
            (self.latest, self.neighbor_latest)
        } else {
            (self.original, self.neighbor_original)
        };
        match self.kind {
            ResizeKind::HeaderHeight => table.table.header_height = main,
            ResizeKind::RowHeight => table.table.row_height = main,
            ResizeKind::Right => {
                if let Some(column) = table.table.columns.get_mut(self.column) {
                    column.width = main;
                }
            }
            ResizeKind::Left { neighbor: neighbor_index } => {
                if let Some(column) = table.table.columns.get_mut(self.column) {
                    column.width = main;
                }
                if let Some(column) = table.table.columns.get_mut(neighbor_index) {
                    column.width = neighbor;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{CellGroups, ResizeKind, compute_resize, ghost_height, next_select_all};

    #[test]
    fn a_dragged_column_is_as_tall_as_the_real_one_but_never_more_than_the_table() {
        let mut table = crate::state::QueryTableFrameObjectV1 {
            query_id: String::new(),
            table: crate::state::QueryTableObjectV1::new(),
        };
        table.table.header_height = 20.0;
        table.table.row_height = 10.0;
        assert_eq!(ghost_height(&table, 500.0, 30), 320.0, "the header and every row on the page");
        assert_eq!(ghost_height(&table, 500.0, 0), 20.0, "a table with no rows is just its header");
        assert_eq!(ghost_height(&table, 35.0, 30), 35.0, "a short table is not overshot");
    }

    #[test]
    fn select_all_cycles_from_the_table_a_column_or_a_header() {
        use CellGroups::{Both, Columns, Headers};
        // Whole table selected: headers, columns, both, headers.
        let mut state = next_select_all(None, None, (false, false));
        assert_eq!(state, (Headers, false));
        state = next_select_all(Some(Headers), Some(state), (true, false));
        assert_eq!(state.0, Columns);
        state = next_select_all(Some(Columns), Some(state), (false, true));
        assert_eq!(state.0, Both);
        state = next_select_all(Some(Both), Some(state), (true, true));
        assert_eq!(state.0, Headers);
        // A column selected: columns, both, headers.
        let mut state = next_select_all(None, None, (false, true));
        assert_eq!(state, (Columns, false));
        state = next_select_all(Some(Columns), Some(state), (false, true));
        assert_eq!(state.0, Both);
        state = next_select_all(Some(Both), Some(state), (true, true));
        assert_eq!(state.0, Headers);
        // A header selected: headers, both, columns.
        let mut state = next_select_all(None, None, (true, false));
        assert_eq!(state, (Headers, true));
        state = next_select_all(Some(Headers), Some(state), (true, false));
        assert_eq!(state.0, Both);
        state = next_select_all(Some(Both), Some(state), (true, true));
        assert_eq!(state.0, Columns);
    }

    #[test]
    fn right_edge_clamps_to_minimum_and_table_width() {
        let (w, _) = compute_resize(ResizeKind::Right, 100.0, 0.0, -500.0, 400.0, 100.0);
        assert_eq!(w, 24.0);
        let (w, _) = compute_resize(ResizeKind::Right, 100.0, 0.0, 900.0, 400.0, 100.0);
        assert_eq!(w, 400.0);
    }

    #[test]
    fn left_edge_moves_width_between_neighbors_without_going_below_minimum() {
        let kind = ResizeKind::Left { neighbor: 0 };
        // Dragging left widens this column and shrinks the neighbor by the same amount.
        let (w, n) = compute_resize(kind, 100.0, 80.0, -30.0, 400.0, 100.0);
        assert_eq!((w, n), (130.0, 50.0));
        // The neighbor stops at the minimum width.
        let (w, n) = compute_resize(kind, 100.0, 80.0, -500.0, 400.0, 100.0);
        assert_eq!((w, n), (156.0, 24.0));
        // Dragging right shrinks this column, stopping at the minimum.
        let (w, n) = compute_resize(kind, 100.0, 80.0, 500.0, 400.0, 100.0);
        assert_eq!((w, n), (24.0, 156.0));
    }

    #[test]
    fn header_height_keeps_room_for_a_data_row() {
        let (h, _) = compute_resize(ResizeKind::HeaderHeight, 20.0, 0.0, 999.0, 400.0, 150.0);
        assert_eq!(h, 150.0);
        let (h, _) = compute_resize(ResizeKind::HeaderHeight, 20.0, 0.0, -999.0, 400.0, 150.0);
        assert_eq!(h, 14.0);
    }

    use super::move_column_to;
    use crate::state::QueryTableColumnV1;

    fn columns() -> Vec<QueryTableColumnV1> {
        ["a", "b", "c", "d"]
            .iter()
            .map(|name| QueryTableColumnV1::field(name.to_string(), name.to_string(), name.to_string()))
            .collect()
    }

    fn order(columns: &[QueryTableColumnV1]) -> String {
        columns.iter().map(|c| c.id.as_str()).collect()
    }

    #[test]
    fn moving_before_and_after_targets() {
        let mut cols = columns();
        move_column_to(&mut cols, 0, 2, false);
        assert_eq!(order(&cols), "bacd");
        let mut cols = columns();
        move_column_to(&mut cols, 0, 2, true);
        assert_eq!(order(&cols), "bcad");
        let mut cols = columns();
        move_column_to(&mut cols, 3, 0, false);
        assert_eq!(order(&cols), "dabc");
        let mut cols = columns();
        move_column_to(&mut cols, 3, 1, true);
        assert_eq!(order(&cols), "abdc");
    }

    #[test]
    fn moving_onto_itself_or_out_of_range_does_nothing() {
        let mut cols = columns();
        move_column_to(&mut cols, 1, 1, true);
        move_column_to(&mut cols, 9, 0, true);
        assert_eq!(order(&cols), "abcd");
    }
}
