use super::render_plan::{PageRenderPageV1, PageRenderWidgetV1};
use crate::state::{QueryResult, QueryTableColumnV1, TextStyleV1, length_to_points};
use crate::ui::workspace::page_layout::common::query_table::{
    QUERY_TABLE_FOOTER_HEIGHT_POINTS, QUERY_TABLE_HEADER_HEIGHT_POINTS,
    QUERY_TABLE_ROW_HEIGHT_POINTS, paginate_query_table_columns, paginate_query_table_rows,
    query_table_rows_for_page_slice,
};

/// Draws one query table widget slice into a PDF content stream.
pub(crate) fn build_query_table_content(
    content: &mut String,
    page: &PageRenderPageV1,
    widget: &PageRenderWidgetV1,
    columns: &[QueryTableColumnV1],
    query_result: Option<&QueryResult>,
    page_height: f64,
) {
    let rect = page_rect(&widget.bounds, page_height);
    let page_width = rect.2;
    let column_slices = paginate_query_table_columns(columns, page_width);
    let column_page_count = column_slices.len().max(1);
    let row_slices = query_result
        .map(|result| paginate_query_table_rows(&result.rows, rect.3))
        .unwrap_or_else(|| vec![Vec::new()]);
    let row_page_count = row_slices.len().max(1);
    let total_page_count = column_page_count.saturating_mul(row_page_count).max(1);
    let page_index = widget.page_index.min(total_page_count.saturating_sub(1));
    let column_index = page_index % column_page_count;
    let row_index = page_index / column_page_count;
    let page_columns = column_slices
        .get(column_index)
        .map(|columns| columns.as_slice())
        .unwrap_or(&[]);
    let page_rows = query_result
        .map(|result| query_table_rows_for_page_slice(&result.rows, rect.3, row_index))
        .unwrap_or_default();

    let (red, green, blue) = (0.2, 0.34, 0.48);
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
    push_rect_fill(content, rect.0, rect.1, rect.2, rect.3);
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
    push_line(content, "1 w");
    push_rect_stroke(content, rect.0, rect.1, rect.2, rect.3);

    let header_height = QUERY_TABLE_HEADER_HEIGHT_POINTS;
    let row_height = QUERY_TABLE_ROW_HEIGHT_POINTS;
    let footer_height = QUERY_TABLE_FOOTER_HEIGHT_POINTS;
    let mut column_x = rect.0;
    for column in page_columns {
        let column_width = column.width.max(1.0);
        let header_rect = (
            column_x,
            rect.1 + rect.3 - header_height,
            column_width,
            header_height,
        );
        push_line(content, "0.94 0.96 0.99 rg");
        push_rect_fill(
            content,
            header_rect.0,
            header_rect.1,
            header_rect.2,
            header_rect.3,
        );
        push_line(content, "0.2 0.34 0.48 RG");
        push_line(content, "0.8 w");
        push_rect_stroke(
            content,
            header_rect.0,
            header_rect.1,
            header_rect.2,
            header_rect.3,
        );
        push_pdf_text(
            content,
            column.label.as_str(),
            &TextStyleV1::default(),
            header_rect.0 + 3.0,
            header_rect.1 + header_rect.3 - 4.0,
        );
        column_x += column_width;
    }

    let mut row_top = rect.1 + rect.3 - header_height;
    for row in &page_rows {
        row_top -= row_height;
        let mut cell_x = rect.0;
        for (column_offset, column) in page_columns.iter().enumerate() {
            let column_width = column.width.max(1.0);
            let body_rect = (cell_x, row_top, column_width, row_height);
            push_line(content, "1 1 1 rg");
            push_rect_fill(content, body_rect.0, body_rect.1, body_rect.2, body_rect.3);
            push_line(content, "0.2 0.34 0.48 RG");
            push_line(content, "0.6 w");
            push_rect_stroke(content, body_rect.0, body_rect.1, body_rect.2, body_rect.3);

            let cell_text = column
                .last_seen_index
                .and_then(|index| row.values.get(index))
                .or_else(|| row.values.get(column_offset))
                .map(|cell| cell.text_or_null())
                .unwrap_or("");
            push_pdf_text(
                content,
                cell_text,
                &TextStyleV1::default(),
                body_rect.0 + 3.0,
                body_rect.1 + body_rect.3 - 4.0,
            );
            cell_x += column_width;
        }
    }

    let label = format!(
        "{} page {} / {}",
        page.label,
        page_index + 1,
        total_page_count
    );
    push_pdf_text(
        content,
        &label,
        &TextStyleV1::default(),
        rect.0 + 4.0,
        rect.1 + footer_height.max(4.0) - 4.0,
    );
}

/// Writes one line of raw PDF content with a trailing newline.
fn push_line(content: &mut String, line: &str) {
    content.push_str(line);
    content.push('\n');
}

/// Appends a filled rectangle command to the content stream.
fn push_rect_fill(content: &mut String, x: f64, y: f64, width: f64, height: f64) {
    push_line(
        content,
        &format!("{x:.2} {y:.2} {width:.2} {height:.2} re f"),
    );
}

/// Appends a stroked rectangle command to the content stream.
fn push_rect_stroke(content: &mut String, x: f64, y: f64, width: f64, height: f64) {
    push_line(
        content,
        &format!("{x:.2} {y:.2} {width:.2} {height:.2} re S"),
    );
}

/// Emits a PDF text object with a simple Helvetica font.
fn push_pdf_text(content: &mut String, text: &str, style: &TextStyleV1, x: f64, y: f64) {
    let escaped = escape_pdf_text(text);
    let font_size = length_to_points(style.font_size).max(6.0);
    let (red, green, blue) = parse_hex_color(&style.color).unwrap_or((0.12, 0.13, 0.14));
    push_line(content, "BT");
    push_line(content, "/F1 1 Tf");
    push_line(
        content,
        &format!("{font_size:.2} 0 0 {font_size:.2} {x:.2} {y:.2} Tm"),
    );
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
    push_line(content, &format!("({escaped}) Tj"));
    push_line(content, "ET");
}

/// Converts a top-left page rectangle into PDF bottom-left coordinates.
fn page_rect(bounds: &crate::state::RectV1, page_height: f64) -> (f64, f64, f64, f64) {
    let x = length_to_points(bounds.x);
    let y = page_height - length_to_points(bounds.y) - length_to_points(bounds.height);
    let width = length_to_points(bounds.width);
    let height = length_to_points(bounds.height);
    (x, y, width, height)
}

/// Escapes one text fragment for use in a PDF string literal.
fn escape_pdf_text(value: &str) -> String {
    value
        .chars()
        .flat_map(|ch| match ch {
            '(' | ')' | '\\' => vec!['\\', ch],
            _ => vec![ch],
        })
        .collect()
}

/// Parses a six-digit hex color into normalized PDF channel values.
fn parse_hex_color(value: &str) -> Option<(f64, f64, f64)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
    ))
}
