pub(crate) mod child;
pub(crate) mod controls;
pub(crate) mod inspector;
pub(crate) mod selection;

use pangocairo::functions as pangocairo;
use relm4::gtk;
use relm4::gtk::pango;

use crate::app_settings::TableTextStylePreference;
use crate::state::{
    PageObjectKindV1, PageObjectV1, QueryResult, QueryTableFrameObjectV1, RectV1, ResultRow,
    TextAlignmentV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::query_table::{
    QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS,
    QUERY_TABLE_ROW_HEIGHT_POINTS, measure_query_table_column_widths, paginate_query_table_columns,
    query_table_page_count, query_table_rows_for_page_slice,
};
use crate::ui::workspace::page_layout::common::query_table_defaults::DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1;
use crate::ui::workspace::page_layout::common::text_layout::{
    PangoTextLayoutSpec, build_pango_text_layout,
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
fn query_table_header_layout_spec(
    label: &str,
    width: f64,
    style: &TableTextStylePreference,
) -> PangoTextLayoutSpec {
    let style = &style.style;
    PangoTextLayoutSpec {
        text: label.to_string(),
        width_points: width,
        font_family: style.font_family.clone(),
        font_size_pt: style
            .size_pt
            .filter(|value| value.is_finite())
            .unwrap_or(12.0),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        alignment: style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Returns a Pango layout specification for query-table body cells.
fn query_table_cell_layout_spec(
    text: &str,
    width: f64,
    style: &TableTextStylePreference,
) -> PangoTextLayoutSpec {
    let style = &style.style;
    PangoTextLayoutSpec {
        text: text.to_string(),
        width_points: width,
        font_family: style.font_family.clone(),
        font_size_pt: style
            .size_pt
            .filter(|value| value.is_finite())
            .unwrap_or(12.0),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        alignment: style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Returns the measured widths that correspond to one visible page slice.
fn query_table_page_widths<'a>(
    all_columns: &'a [crate::state::QueryTableColumnV1],
    page_columns: &[&'a crate::state::QueryTableColumnV1],
    all_widths: &'a [f64],
) -> &'a [f64] {
    let Some(first_column) = page_columns.first() else {
        return &all_widths[0..0];
    };

    let visible_columns: Vec<&crate::state::QueryTableColumnV1> =
        all_columns.iter().filter(|column| column.visible).collect();
    let Some(start_index) = visible_columns
        .iter()
        .position(|candidate| std::ptr::eq(*candidate, *first_column))
    else {
        return &all_widths[0..0];
    };

    let end_index = start_index
        .saturating_add(page_columns.len())
        .min(all_widths.len());
    &all_widths[start_index..end_index]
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

    // Measure column widths using the shared helper and the hard-coded defaults.
    let typography = DEFAULT_QUERY_TABLE_TYPOGRAPHY_V1;
    let column_widths: Vec<f64> = measure_query_table_column_widths(
        &query_table.table.columns,
        query_result.map(|r| &r.rows[..]).unwrap_or(&[]),
        &typography,
        |text, font_size| {
            let layout = build_pango_text_layout(
                pango_context,
                &PangoTextLayoutSpec {
                    text: text.to_string(),
                    width_points: 1000.0,
                    font_family: None,
                    font_size_pt: font_size,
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
    );

    let page_column_widths =
        query_table_page_widths(&query_table.table.columns, columns, &column_widths);

    for (column, &width) in columns.iter().zip(page_column_widths.iter()) {
        let width = width.max(1.0);
        context.set_source_rgba(0.94, 0.96, 0.99, if page_index > 0 { 0.84 } else { 1.0 });
        context.rectangle(cursor_x, rect.y, width, header_height);
        let _ = context.fill_preserve();
        context.set_source_rgb(0.2, 0.34, 0.48);
        let _ = context.stroke();

        let layout = build_pango_text_layout(
            pango_context,
            &query_table_header_layout_spec(&column.label, width, &column.header_style),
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
        for (column_offset, (column, &width)) in
            columns.iter().zip(page_column_widths.iter()).enumerate()
        {
            let width = width.max(1.0);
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
                &query_table_cell_layout_spec(&cell_text, width, &column.body_style),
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

    use super::{
        QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS,
        QUERY_TABLE_ROW_HEIGHT_POINTS, query_table_cell_layout_spec,
        query_table_header_layout_spec, query_table_page_widths, query_table_visible_rows,
    };
    use crate::app_settings::{TableTextStylePreference, TextStyleConfig};
    use crate::state::{
        QueryResult, QueryTableColumnV1, ResultCell, ResultColumn, ResultRow, TextAlignmentV1,
    };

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
        let style = TableTextStylePreference::default();

        let spec = query_table_header_layout_spec(label, width, &style);

        assert_eq!(spec.text, label, "Text should match the label.");
        assert_eq!(
            spec.width_points, width,
            "Width should match the measured column width."
        );
    }

    /// Confirms the header layout spec preserves alignment and style flags.
    #[test]
    fn query_table_layout_specs_preserve_saved_header_and_body_styles() {
        let header_style = TableTextStylePreference {
            enabled: true,
            style: TextStyleConfig {
                font_family: Some("Serif".to_string()),
                size_pt: Some(14.0),
                bold: true,
                italic: true,
                underline: true,
                text_color: "#111111".to_string(),
                background_color: "#eeeeee".to_string(),
                alignment: TextAlignmentV1::Right,
            },
        };
        let body_style = TableTextStylePreference {
            enabled: true,
            style: TextStyleConfig {
                font_family: Some("Sans".to_string()),
                size_pt: Some(10.0),
                bold: false,
                italic: true,
                underline: false,
                text_color: "#222222".to_string(),
                background_color: "#ffffff".to_string(),
                alignment: TextAlignmentV1::Center,
            },
        };

        let header_spec = query_table_header_layout_spec("Header", 120.0, &header_style);
        let body_spec = query_table_cell_layout_spec("Body", 90.0, &body_style);

        assert_eq!(header_spec.font_family.as_deref(), Some("Serif"));
        assert_eq!(header_spec.font_size_pt, 14.0);
        assert!(header_spec.bold, "Header bold should be preserved.");
        assert!(header_spec.italic, "Header italic should be preserved.");
        assert!(
            header_spec.underline,
            "Header underline should be preserved."
        );
        assert_eq!(header_spec.alignment, TextAlignmentV1::Right);
        assert_eq!(header_spec.wrap, false, "Header should not wrap.");
        assert_eq!(header_spec.ellipsize, pango::EllipsizeMode::End);

        assert_eq!(body_spec.font_family.as_deref(), Some("Sans"));
        assert_eq!(body_spec.font_size_pt, 10.0);
        assert!(!body_spec.bold, "Body bold should be preserved.");
        assert!(body_spec.italic, "Body italic should be preserved.");
        assert!(!body_spec.underline, "Body underline should be preserved.");
        assert_eq!(body_spec.alignment, TextAlignmentV1::Center);
        assert_eq!(body_spec.wrap, false, "Body should not wrap.");
        assert_eq!(body_spec.ellipsize, pango::EllipsizeMode::End);
    }

    /// Confirms the cell layout spec uses the measured column width.
    #[test]
    fn query_table_cell_layout_spec_clips_to_the_cell_bounds() {
        let text = "Very long text that should be clipped";
        let width = 100.0;
        let style = TableTextStylePreference {
            enabled: true,
            style: TextStyleConfig {
                font_family: Some("Sans".to_string()),
                size_pt: Some(12.0),
                bold: false,
                italic: false,
                underline: false,
                text_color: "#222222".to_string(),
                background_color: "#ffffff".to_string(),
                alignment: TextAlignmentV1::Center,
            },
        };

        let spec = query_table_cell_layout_spec(text, width, &style);

        assert_eq!(spec.text, text, "Text should match the cell content.");
        assert_eq!(
            spec.width_points, width,
            "Width should match the measured cell width."
        );
        assert_eq!(spec.font_family.as_deref(), Some("Sans"));
        assert_eq!(spec.font_size_pt, 12.0);
        assert_eq!(
            spec.alignment,
            TextAlignmentV1::Center,
            "Alignment should be preserved."
        );
        assert_eq!(spec.wrap, false, "Cell should not wrap.");
        assert_eq!(
            spec.ellipsize,
            pango::EllipsizeMode::End,
            "Cell should use end ellipsization."
        );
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

        assert!(
            visible_rows.is_empty(),
            "Empty result should have no visible rows."
        );
    }
    #[test]
    fn query_table_body_cells_use_the_measured_column_widths() {
        let columns = vec![
            QueryTableColumnV1::field(
                "a".to_string(),
                "field-a".to_string(),
                "Header A".to_string(),
            ),
            QueryTableColumnV1::field(
                "b".to_string(),
                "field-b".to_string(),
                "Header B".to_string(),
            ),
            QueryTableColumnV1::field(
                "c".to_string(),
                "field-c".to_string(),
                "Header C".to_string(),
            ),
        ];
        let all_widths = vec![101.0, 202.0, 303.0];
        let page_columns = vec![&columns[1], &columns[2]];

        let page_widths = query_table_page_widths(&columns, &page_columns, &all_widths);

        assert_eq!(page_widths, &[202.0, 303.0]);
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
