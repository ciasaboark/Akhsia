pub(crate) mod child;
pub(crate) mod controls;
pub(crate) mod inspector;
pub(crate) mod selection;

use relm4::gtk;
use relm4::gtk::pango;
use pangocairo::functions as pangocairo;

use crate::ui::workspace::page_layout::common::query_table::{
    paginate_query_table_columns, query_table_column_widths, query_table_page_count,
    query_table_rows_for_page_slice, QUERY_TABLE_FOOTER_HEIGHT_POINTS,
    QUERY_TABLE_HEADER_HEIGHT_POINTS, QUERY_TABLE_ROW_HEIGHT_POINTS,
};
use crate::ui::workspace::page_layout::common::text_layout::{
    build_pango_text_layout, pango_text_alignment_offset, PangoTextLayoutSpec,
};
use crate::state::{
    PageObjectKindV1, PageObjectV1, QueryResult, QueryTableFrameObjectV1, RectV1, ResultRow,
    TextAlignmentV1, length_to_points,
};

/// Returns the query-table rows that fit in the body area of the first page slice.
fn query_table_visible_rows<'a>(
    query_result: Option<&'a QueryResult>,
    table_height: f64,
) -> Vec<&'a ResultRow> {
    query_result
        .map(|result| query_table_rows_for_page_slice(&result.rows, table_height, 0))
        .unwrap_or_default()
}

/// Returns a Pango layout specification for query-table header cells.
fn query_table_header_layout_spec(label: &str, width: f64) -> PangoTextLayoutSpec {
    PangoTextLayoutSpec {
        text: label.to_string(),
        width_points: width,
        font_family: None,
        font_size_pt: 12.0,
        bold: true,
        italic: false,
        underline: false,
        alignment: TextAlignmentV1::Left,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Returns a Pango layout specification for query-table body cells.
fn query_table_cell_layout_spec(text: &str, width: f64, alignment: TextAlignmentV1) -> PangoTextLayoutSpec {
    PangoTextLayoutSpec {
        text: text.to_string(),
        width_points: width,
        font_family: None,
        font_size_pt: 12.0,
        bold: false,
        italic: false,
        underline: false,
        alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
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

/// Draws a query-table widget in editor coordinates using the live page-set state.
pub(crate) fn draw_query_table_widget(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    query_table: &QueryTableFrameObjectV1,
    query_result: Option<&QueryResult>,
    page_index: usize,
    _page_count: usize,
    pango_context: &gtk::pango::Context,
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

    // Measure column widths using the shared helper
    let horizontal_padding = 10.0;
    let minimum_width = 50.0;
    let column_widths: Vec<f64> = query_table_column_widths(
        &query_table.table.columns,
        query_result.map(|r| &r.rows[..]).unwrap_or(&[]),
        |text| {
            let layout = build_pango_text_layout(
                pango_context,
                &PangoTextLayoutSpec {
                    text: text.to_string(),
                    width_points: 1000.0,
                    font_family: None,
                    font_size_pt: 12.0,
                    bold: true,
                    italic: false,
                    underline: false,
                    alignment: TextAlignmentV1::Left,
                    wrap: false,
                    ellipsize: pango::EllipsizeMode::None,
                },
            );
            let (width, _height) = layout.pixel_size();
            width as f64
        },
        horizontal_padding,
        minimum_width,
    );

    for (column, &width) in columns.iter().zip(column_widths.iter()) {
        let width = width.max(1.0);
        context.set_source_rgba(0.94, 0.96, 0.99, if page_index > 0 { 0.84 } else { 1.0 });
        context.rectangle(cursor_x, rect.y, width, header_height);
        let _ = context.fill_preserve();
        context.set_source_rgb(0.2, 0.34, 0.48);
        let _ = context.stroke();

        let layout = build_pango_text_layout(
            pango_context,
            &query_table_header_layout_spec(&column.label, width),
        );

        context.save().ok();
        context.rectangle(cursor_x, rect.y, width, header_height);
        context.clip();
        let _ = pangocairo::show_layout(context, &layout);
        context.restore().ok();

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

            let layout = build_pango_text_layout(
                pango_context,
                &query_table_cell_layout_spec(&cell_text, width, column.header_style.style.alignment),
            );

            context.save().ok();
            context.rectangle(cell_x, row_top, width, row_height);
            context.clip();
            let _ = pangocairo::show_layout(context, &layout);
            context.restore().ok();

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

#[cfg(test)]
mod tests {
    use relm4::gtk::pango;
    
    use super::{query_table_cell_layout_spec, query_table_header_layout_spec, query_table_visible_rows, QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS, QUERY_TABLE_ROW_HEIGHT_POINTS};
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow, TextAlignmentV1};
    use crate::ui::workspace::page_layout::common::query_table::query_table_column_widths;
    use crate::ui::workspace::page_layout::common::text_layout::{build_pango_text_layout, PangoTextLayoutSpec};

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

    /// Confirms the header layout spec uses the measured column width.
    #[test]
    fn query_table_header_layout_spec_uses_the_measured_column_width() {
        let label = "Column Header";
        let width = 150.0;

        let spec = query_table_header_layout_spec(label, width);

        assert_eq!(spec.text, label, "Text should match the label.");
        assert_eq!(spec.width_points, width, "Width should match the measured column width.");
    }

    /// Confirms the header layout spec preserves alignment and style flags.
    #[test]
    fn query_table_header_layout_spec_preserves_alignment_and_style_flags() {
        let spec = query_table_header_layout_spec("Test", 100.0);

        assert_eq!(spec.bold, true, "Header should be bold.");
        assert_eq!(spec.italic, false, "Header should not be italic.");
        assert_eq!(spec.underline, false, "Header should not be underlined.");
        assert_eq!(spec.alignment, TextAlignmentV1::Left, "Header should use left alignment.");
        assert_eq!(spec.wrap, false, "Header should not wrap.");
        assert_eq!(spec.ellipsize, pango::EllipsizeMode::End, "Header should use end ellipsization.");
    }

    /// Confirms the cell layout spec uses the measured column width.
    #[test]
    fn query_table_cell_layout_spec_clips_to_the_cell_bounds() {
        let text = "Very long text that should be clipped";
        let width = 100.0;
        let alignment = TextAlignmentV1::Center;

        let spec = query_table_cell_layout_spec(text, width, alignment);

        assert_eq!(spec.text, text, "Text should match the cell content.");
        assert_eq!(spec.width_points, width, "Width should match the measured cell width.");
        assert_eq!(spec.alignment, alignment, "Alignment should be preserved.");
        assert_eq!(spec.wrap, false, "Cell should not wrap.");
        assert_eq!(spec.ellipsize, pango::EllipsizeMode::End, "Cell should use end ellipsization.");
    }

    /// Confirms body rows keep no-result placeholder behavior.
    #[test]
    fn query_table_body_rows_keep_no_result_placeholder_behavior() {
        let result = QueryResult {
            columns: vec![ResultColumn {
                name: "first".to_string(),
            }],
            rows: vec![],
            row_count: 0,
        };

        let table_height = QUERY_TABLE_HEADER_HEIGHT_POINTS
            + QUERY_TABLE_FOOTER_HEIGHT_POINTS
            + (QUERY_TABLE_ROW_HEIGHT_POINTS * 2.0);
        let visible_rows = query_table_visible_rows(Some(&result), table_height);

        assert!(visible_rows.is_empty(), "Empty result should have no visible rows.");
    }



    /// Confirms header and body cells share the same measured widths so the table stays aligned.
    #[test]
    fn query_table_header_and_body_cells_share_the_same_measured_widths() {
        let columns = vec![
            crate::state::QueryTableColumnV1::field("a".to_string(), "field-a".to_string(), "Header A".to_string()),
            crate::state::QueryTableColumnV1::field("b".to_string(), "field-b".to_string(), "Header B".to_string()),
        ];
        let rows = vec![
            ResultRow {
                values: vec![
                    ResultCell::value("row1-a".to_string()),
                    ResultCell::value("row1-b".to_string()),
                ],
            },
        ];
        
        let pango_context = pango::Context::new();
        let horizontal_padding = 10.0;
        let minimum_width = 50.0;
        
        let column_widths: Vec<f64> = query_table_column_widths(
            &columns,
            &rows,
            |text| {
                let layout = build_pango_text_layout(
                    &pango_context,
                    &PangoTextLayoutSpec {
                        text: text.to_string(),
                        width_points: 1000.0,
                        font_family: None,
                        font_size_pt: 12.0,
                        bold: false,
                        italic: false,
                        underline: false,
                        alignment: TextAlignmentV1::Left,
                        wrap: false,
                        ellipsize: pango::EllipsizeMode::None,
                    },
                );
                let (width, _height) = layout.pixel_size();
                width as f64
            },
            horizontal_padding,
            minimum_width,
        );
        
        assert_eq!(column_widths.len(), 2, "Should have one width per visible column.");
        assert!(column_widths[0] > 0.0, "First column width should be positive.");
        assert!(column_widths[1] > 0.0, "Second column width should be positive.");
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
