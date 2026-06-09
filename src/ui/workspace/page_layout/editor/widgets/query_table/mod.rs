pub(crate) mod child;
pub(crate) mod controls;
pub(crate) mod inspector;
pub(crate) mod selection;

use relm4::gtk;

use crate::ui::workspace::page_layout::common::query_table::{
    paginate_query_table_columns, query_table_page_count, query_table_rows_for_page_slice,
    QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS,
    QUERY_TABLE_ROW_HEIGHT_POINTS,
};
use crate::state::{
    PageObjectKindV1, PageObjectV1, QueryResult, QueryTableFrameObjectV1, RectV1, ResultRow,
    length_to_points,
};

/// Draws a query-table widget in editor coordinates using the live page-set state.
pub(crate) fn draw_query_table_widget(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    query_table: &QueryTableFrameObjectV1,
    query_result: Option<&QueryResult>,
    page_index: usize,
    _page_count: usize,
) {
    let rect = rect_to_points(&object.top_left_rect());
    let slices = paginate_query_table_columns(&query_table.table.columns, rect.width);
    let Some(columns) = slices.get(page_index) else {
        return;
    };

    let header_height = QUERY_TABLE_HEADER_HEIGHT_POINTS;
    let footer_height = QUERY_TABLE_FOOTER_HEIGHT_POINTS;
    let row_height = QUERY_TABLE_ROW_HEIGHT_POINTS;
    let visible_rows = query_table_visible_rows(query_result, rect.height);
    let mut cursor_x = rect.x;
    context.save().ok();
    if page_index > 0 {
        context.set_source_rgba(0.2, 0.34, 0.48, 0.16);
    } else {
        context.set_source_rgba(0.2, 0.34, 0.48, 0.12);
    }
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.fill_preserve();
    context.set_source_rgb(0.2, 0.34, 0.48);
    context.set_line_width(1.0);
    let _ = context.stroke();

    let _ = context.save();
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    context.clip();

    for column in columns {
        let width = column.width.max(1.0);
        context.set_source_rgba(0.94, 0.96, 0.99, if page_index > 0 { 0.84 } else { 1.0 });
        context.rectangle(cursor_x, rect.y, width, header_height);
        let _ = context.fill_preserve();
        context.set_source_rgb(0.2, 0.34, 0.48);
        let _ = context.stroke();
        context.move_to(cursor_x + 3.0, rect.y + 12.0);
        let _ = context.show_text(&column.label);
        cursor_x += width;
    }

    let mut row_top = rect.y + header_height;
    for row in &visible_rows {
        if row_top + row_height > rect.y + rect.height - footer_height {
            break;
        }

        let mut cell_x = rect.x;
        for (column_offset, column) in columns.iter().enumerate() {
            let width = column.width.max(1.0);
            context.set_source_rgba(1.0, 1.0, 1.0, if page_index > 0 { 0.82 } else { 1.0 });
            context.rectangle(cell_x, row_top, width, row_height);
            let _ = context.fill_preserve();
            context.set_source_rgb(0.2, 0.34, 0.48);
            let _ = context.stroke();

            let cell_text = column
                .last_seen_index
                .and_then(|index| row.values.get(index))
                .or_else(|| row.values.get(column_offset))
                .map(|cell| cell.text_or_null())
                .unwrap_or("");
            context.move_to(cell_x + 3.0, row_top + row_height - 4.0);
            let _ = context.show_text(cell_text);
            cell_x += width;
        }

        row_top += row_height;
    }

    context.move_to(rect.x + 4.0, rect.y + rect.height - 4.0);
    let _ = context.show_text(&format!(
        "{} page {} / {}",
        query_table.query_name,
        page_index + 1,
        query_table_page_count(&query_table.table.columns, rect.width)
    ));
    let _ = context.restore();
    let _ = context.restore();
}

/// Returns the query-table rows that fit in the body area of the first page slice.
fn query_table_visible_rows<'a>(
    query_result: Option<&'a QueryResult>,
    table_height: f64,
) -> Vec<&'a ResultRow> {
    query_result
        .map(|result| query_table_rows_for_page_slice(&result.rows, table_height, 0))
        .unwrap_or_default()
}

/// Returns the number of horizontal continuation pages required by the current objects.
pub(crate) fn page_continuation_count(objects: &[PageObjectV1], _page_width: f64) -> usize {
    let continuation_pages = objects
        .iter()
        .filter_map(|object| match &object.kind {
            PageObjectKindV1::QueryTable(query_table) => Some(query_table_page_count(
                &query_table.table.columns,
                length_to_points(object.top_left_rect().width),
            )),
            _ => None,
        })
        .max()
        .unwrap_or(1);
    continuation_pages.max(1)
}

/// Converts a stored page-object rectangle into point coordinates for rendering.
fn rect_to_points(rect: &RectV1) -> PointRect {
    PointRect {
        x: length_to_points(rect.x),
        y: length_to_points(rect.y),
        width: length_to_points(rect.width),
        height: length_to_points(rect.height),
    }
}

#[cfg(test)]
mod tests {
    use super::{query_table_visible_rows, QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS, QUERY_TABLE_ROW_HEIGHT_POINTS};
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};

    /// Confirms query-table preview rows are sliced to the first visible body page.
    #[test]
    fn query_table_visible_rows_returns_only_rows_that_fit_in_the_first_slice() {
        let result = QueryResult {
            columns: vec![ResultColumn {
                name: "first".to_string(),
            }],
            rows: vec![
                ResultRow {
                    values: vec![ResultCell::value("row-1".to_string())],
                },
                ResultRow {
                    values: vec![ResultCell::value("row-2".to_string())],
                },
                ResultRow {
                    values: vec![ResultCell::value("row-3".to_string())],
                },
            ],
            row_count: 3,
        };

        /*
         * The visible-row helper should only return the rows that fit in the
         * first page body. Using a height that fits exactly two body rows keeps
         * the test deterministic and guards the editor preview against drawing
         * rows through the footer label.
         */
        let table_height = QUERY_TABLE_HEADER_HEIGHT_POINTS
            + QUERY_TABLE_FOOTER_HEIGHT_POINTS
            + (QUERY_TABLE_ROW_HEIGHT_POINTS * 2.0);
        let visible_rows = query_table_visible_rows(Some(&result), table_height);

        assert_eq!(visible_rows.len(), 2);
        assert_eq!(visible_rows[0].values[0].text.as_deref(), Some("row-1"));
        assert_eq!(visible_rows[1].values[0].text.as_deref(), Some("row-2"));
    }

    /// Confirms missing query results do not crash the preview helper.
    #[test]
    fn query_table_visible_rows_returns_empty_rows_when_no_result_is_available() {
        let visible_rows = query_table_visible_rows(None, 200.0);
        assert!(visible_rows.is_empty());
    }
}

/// Stores a rectangle in point-space editor coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PointRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
