pub(crate) mod child;
pub(crate) mod controls;
pub(crate) mod inspector;
pub(crate) mod selection;
pub(crate) mod table_controls;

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
    unassigned: bool,
    page_index: usize,
    page_count: usize,
    _pango_context: &gtk::pango::Context,
) {
    let rect = rect_to_points(&object.top_left_rect());
    let slices = crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns_fit(
        &query_table.table.columns,
        rect.width,
        crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&query_table.table),
    );
    if slices.get(page_index).is_none() {
        return;
    }

    // Continuation pages are dimmed so they read as derived copies of the first page.
    let _ = context.save();
    if page_index > 0 {
        context.push_group();
    }
    crate::ui::workspace::page_layout::renderer::cairo_draw::draw_query_table_for_editor(
        context,
        object,
        query_table,
        query_result,
        unassigned,
        page_index,
        page_count,
    );
    if page_index > 0 {
        let _ = context.pop_group_to_source();
        let _ = context.paint_with_alpha(0.6);
    }
    if page_index == 0 {
        let hidden = query_table.table.columns.iter().filter(|column| !column.visible).count();
        if hidden > 0 {
            draw_hidden_columns_badge(context, &rect, hidden);
        }
    }
    let _ = context.restore();
}

/// Draws an editor-only "N hidden" pill above the table's top-right corner.
fn draw_hidden_columns_badge(context: &gtk::cairo::Context, rect: &PointRect, hidden: usize) {
    let text = format!("{hidden} hidden");
    context.select_font_face("Sans", gtk::cairo::FontSlant::Normal, gtk::cairo::FontWeight::Bold);
    context.set_font_size(8.0);
    let Ok(extents) = context.text_extents(&text) else {
        return;
    };
    let (width, height) = (extents.width() + 10.0, 13.0);
    let (x, y) = (rect.x + rect.width - width, rect.y - height - 2.0);
    context.set_source_rgba(0.85, 0.35, 0.1, 0.95);
    context.rectangle(x, y, width, height);
    let _ = context.fill();
    context.set_source_rgb(1.0, 1.0, 1.0);
    context.move_to(x + 5.0, y + height - 3.5);
    let _ = context.show_text(&text);
}

/// Returns the number of horizontal continuation pages required by the current objects.
pub(crate) fn page_continuation_count(objects: &[PageObjectV1], _page_width: f64) -> usize {
    let continuation_pages = objects
        .iter()
        .filter_map(|object| match &object.kind {
            PageObjectKindV1::QueryTable(query_table) => Some(
                crate::ui::workspace::page_layout::common::query_table::query_table_page_count_fit(
                    &query_table.table.columns,
                    length_to_points(object.top_left_rect().width),
                    crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&query_table.table),
                ),
            ),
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
                source: None,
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
                source: None,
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
