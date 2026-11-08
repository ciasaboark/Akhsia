//! Drag-and-drop reordering of query-table columns by their header cells.

use crate::state::{PageObjectKindV1, PageObjectV1, QueryTableColumnV1, QueryTableFrameObjectV1};
use crate::ui::workspace::page_layout::common::query_table::{
    QUERY_TABLE_HEADER_HEIGHT_POINTS,
};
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

/// Returns the column of `table` whose cell is at page-local x on editor page `page_index`.
pub(crate) fn column_at(
    object_rect_x: f64,
    object_width: f64,
    table: &QueryTableFrameObjectV1,
    page_index: usize,
    page_x: f64,
) -> Option<ColumnHit> {
    use crate::ui::workspace::page_layout::common::query_table::{ColumnFit, paginate_query_table_columns_fit};
    let fit = ColumnFit::from_borders(&table.table.borders);
    let slices = paginate_query_table_columns_fit(&table.table.columns, object_width, fit);
    let slice = slices.get(page_index)?;
    let usable = (object_width - fit.fixed).max(1.0);
    let mut left = object_rect_x + fit.fixed / 2.0;
    let last = slice.len().checked_sub(1)?;
    for (position, column) in slice.iter().enumerate() {
        let width = column.width.max(1.0).min(usable);
        let right = left + width;
        if page_x >= left && (page_x < right || position == last && page_x <= right) {
            let column_index = table
                .table
                .columns
                .iter()
                .position(|candidate| std::ptr::eq(candidate, *column))?;
            return Some(ColumnHit { column_index, left, right });
        }
        left = right + fit.per_column;
    }
    None
}

/// Returns true when a page-local y is inside the table's header band.
pub(crate) fn in_header_band(object_top: f64, page_y: f64) -> bool {
    page_y >= object_top && page_y <= object_top + QUERY_TABLE_HEADER_HEIGHT_POINTS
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

#[cfg(test)]
mod tests {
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
