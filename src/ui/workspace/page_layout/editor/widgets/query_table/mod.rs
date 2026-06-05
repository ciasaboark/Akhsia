pub(crate) mod child;
pub(crate) mod controls;
pub(crate) mod inspector;
pub(crate) mod selection;

use relm4::gtk;

use crate::ui::workspace::page_layout::common::query_table::{
    paginate_query_table_columns, query_table_page_count,
};
use crate::state::{PageObjectKindV1, PageObjectV1, QueryTableFrameObjectV1, RectV1, length_to_points};

/// Draws a query-table widget in editor coordinates using the live page-set state.
pub(crate) fn draw_query_table_widget(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    query_table: &QueryTableFrameObjectV1,
    page_index: usize,
    _page_count: usize,
) {
    let rect = rect_to_points(&object.top_left_rect());
    let slices = paginate_query_table_columns(&query_table.table.columns, rect.width);
    let Some(columns) = slices.get(page_index) else {
        return;
    };

    let header_height = 18.0;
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

    context.move_to(rect.x + 4.0, rect.y + rect.height - 4.0);
    let _ = context.show_text(&format!(
        "{} page {} / {}",
        query_table.query_name,
        page_index + 1,
        query_table_page_count(&query_table.table.columns, rect.width)
    ));
    let _ = context.restore();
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

/// Stores a rectangle in point-space editor coordinates.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PointRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}
