//! Drawing a table of query results for the preview of a report that has only a table.
//!
//! A report without pages has no page to draw, so its preview is the table itself, drawn plainly: the header, and as
//! many of the first rows as are wanted. Every column is drawn, unless there are far too many for any of them to be
//! seen, and then the first ones are drawn and the right edge fades out. The text goes through [`draw_cell_text`], so
//! the redaction policy that the preview is drawn under applies to it as it does to a table on a page.

use relm4::gtk::cairo;

use crate::state::{LengthV1, QueryResult, TextStyleV1};
use crate::ui::workspace::page_layout::renderer::redaction::Content;

use super::{
    DEFAULT_TABLE_FONT_SIZE_POINTS, DEFAULT_TABLE_HEADER_FILL, DEFAULT_TABLE_TEXT_COLOR, PointRect, Rgba, TABLE_CELL_PADDING_POINTS,
    draw_cell_text, make_cell_layout, measuring_context, parse_color, set_color, text_context, text_width_points,
};

/// The most columns that are drawn. A table with more is cut off at the right, where it fades out.
const MAX_COLUMNS: usize = 40;
/// The most rows that are drawn.
const MAX_ROWS: usize = 48;
/// How many rows are measured to find how wide a column is.
const SAMPLE_ROWS: usize = 40;
/// The fewest rows the table is drawn as having, so that a short result is not drawn as a thin strip.
const MIN_ROWS: usize = 4;
/// The narrowest and the widest a column is drawn, in points.
const MIN_COLUMN_WIDTH: f64 = 48.0;
const MAX_COLUMN_WIDTH: f64 = 220.0;
/// The height of the header and of a row, in points.
const HEADER_HEIGHT: f64 = 24.0;
const ROW_HEIGHT: f64 = 18.0;
/// How wide the fade at the right edge of a cut-off table is, in points.
const FADE_WIDTH: f64 = 60.0;

/// How big a result is drawn, worked out before it is drawn so that the picture can be sized to fit it.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct TableMetrics {
    /// Width of the table in points.
    pub(crate) width: f64,
    /// Height of the table in points.
    pub(crate) height: f64,
    /// The width of each column that is drawn.
    columns: Vec<f64>,
    /// How many rows are drawn.
    rows: usize,
    /// Whether columns were left out, so that the right edge fades.
    faded: bool,
}

/// The columns that are drawn out of `count` columns, and whether some are left out.
fn columns_shown(count: usize) -> (usize, bool) {
    (count.min(MAX_COLUMNS), count > MAX_COLUMNS)
}

fn style(header: bool) -> TextStyleV1 {
    TextStyleV1 {
        font_size: LengthV1::points(DEFAULT_TABLE_FONT_SIZE_POINTS),
        bold: header,
        color: DEFAULT_TABLE_TEXT_COLOR.to_string(),
        ..TextStyleV1::default()
    }
}

/// Works out how big the table of a result is drawn. `None` when the result has no columns, so that there is no table.
pub(crate) fn measure_result_table(result: &QueryResult) -> Option<TableMetrics> {
    if result.columns.is_empty() {
        return None;
    }
    let context = measuring_context()?;
    let (header_style, body_style) = (style(true), style(false));
    let (shown, faded) = columns_shown(result.columns.len());
    let columns: Vec<f64> = result
        .columns
        .iter()
        .take(shown)
        .enumerate()
        .map(|(index, column)| {
            let mut widest = text_width_points(&context, &column.name, &header_style);
            for row in result.rows.iter().take(SAMPLE_ROWS) {
                if let Some(cell) = row.values.get(index) {
                    widest = widest.max(text_width_points(&context, cell.text_or_null(), &body_style));
                }
            }
            (widest + TABLE_CELL_PADDING_POINTS * 2.0).clamp(MIN_COLUMN_WIDTH, MAX_COLUMN_WIDTH)
        })
        .collect();
    let rows = result.rows.len().min(MAX_ROWS);
    Some(TableMetrics {
        width: columns.iter().sum(),
        height: HEADER_HEIGHT + rows.max(MIN_ROWS) as f64 * ROW_HEIGHT,
        columns,
        rows,
        faded,
    })
}

/// Draws the table of a result with its top-left corner at the origin, as [`measure_result_table`] sized it.
pub(crate) fn draw_result_table(cr: &cairo::Context, result: &QueryResult, metrics: &TableMetrics) {
    let context = text_context(cr);
    let (header_style, body_style) = (style(true), style(false));
    let header_layout = make_cell_layout(&context, &header_style, false);
    let body_layout = make_cell_layout(&context, &body_style, false);
    let header_color = parse_color(&header_style.color).unwrap_or(Rgba(0.07, 0.07, 0.07, 1.0));
    let body_color = parse_color(&body_style.color).unwrap_or(Rgba(0.07, 0.07, 0.07, 1.0));

    let _ = cr.save();
    cr.rectangle(0.0, 0.0, metrics.width, metrics.height);
    cr.clip();
    if let Some(fill) = parse_color(DEFAULT_TABLE_HEADER_FILL) {
        set_color(cr, fill);
        cr.rectangle(0.0, 0.0, metrics.width, HEADER_HEIGHT);
        let _ = cr.fill();
    }

    let mut x = 0.0;
    for (index, width) in metrics.columns.iter().enumerate() {
        let inset = |top: f64, height: f64| PointRect {
            x: x + TABLE_CELL_PADDING_POINTS,
            y: top,
            width: (width - TABLE_CELL_PADDING_POINTS * 2.0).max(1.0),
            height,
        };
        draw_cell_text(cr, &header_layout, &result.columns[index].name, header_color, inset(0.0, HEADER_HEIGHT), false, Content::HeaderCell);
        for (row_index, row) in result.rows.iter().take(metrics.rows).enumerate() {
            let text = row.values.get(index).map_or("", |cell| cell.text_or_null());
            let top = HEADER_HEIGHT + row_index as f64 * ROW_HEIGHT;
            draw_cell_text(cr, &body_layout, text, body_color, inset(top, ROW_HEIGHT), false, Content::BodyCell);
        }
        x += width;
    }

    // Light rules under the header and between the rows, over the whole height that the table is drawn as having.
    set_color(cr, Rgba(0.85, 0.87, 0.9, 1.0));
    cr.set_line_width(0.5);
    for line in 0..=metrics.rows.max(MIN_ROWS) {
        let y = HEADER_HEIGHT + line as f64 * ROW_HEIGHT;
        cr.move_to(0.0, y);
        cr.line_to(metrics.width, y);
    }
    let _ = cr.stroke();

    if metrics.faded && metrics.width > FADE_WIDTH {
        let fade = cairo::LinearGradient::new(metrics.width - FADE_WIDTH, 0.0, metrics.width, 0.0);
        fade.add_color_stop_rgba(0.0, 1.0, 1.0, 1.0, 0.0);
        fade.add_color_stop_rgba(1.0, 1.0, 1.0, 1.0, 1.0);
        let _ = cr.set_source(&fade);
        cr.rectangle(metrics.width - FADE_WIDTH, 0.0, FADE_WIDTH, metrics.height);
        let _ = cr.fill();
    }
    let _ = cr.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};
    use crate::ui::workspace::page_layout::renderer::redaction::{self, SkeletonPolicy};
    use std::rc::Rc;

    fn result(columns: usize, rows: usize) -> QueryResult {
        QueryResult {
            columns: (0..columns).map(|index| ResultColumn::new(format!("Column {index}"), None)).collect(),
            rows: (0..rows)
                .map(|row| ResultRow { values: (0..columns).map(|column| ResultCell::value(format!("value {row}-{column}"))).collect() })
                .collect(),
            row_count: rows,
        }
    }

    /// Draws a result onto a white surface and returns its pixels as blue, green, red, alpha.
    fn pixels(result: &QueryResult) -> Vec<u8> {
        let metrics = measure_result_table(result).expect("a result with columns has a table");
        let mut surface =
            cairo::ImageSurface::create(cairo::Format::ARgb32, metrics.width.ceil() as i32, metrics.height.ceil() as i32).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            let _ = cr.paint();
            draw_result_table(&cr, result, &metrics);
        }
        surface.flush();
        surface.data().unwrap().to_vec()
    }

    /// How many pixels are dark, as the text of a table is.
    fn dark(pixels: &[u8]) -> usize {
        pixels.chunks_exact(4).filter(|pixel| pixel[0] < 100 && pixel[1] < 100 && pixel[2] < 100).count()
    }

    #[test]
    fn a_result_with_no_columns_has_no_table() {
        assert_eq!(measure_result_table(&result(0, 3)), None);
    }

    #[test]
    fn every_column_is_drawn_until_there_are_far_too_many() {
        assert_eq!(columns_shown(12), (12, false));
        assert_eq!(columns_shown(MAX_COLUMNS), (MAX_COLUMNS, false));
        assert_eq!(columns_shown(MAX_COLUMNS + 1), (MAX_COLUMNS, true));
        let metrics = measure_result_table(&result(MAX_COLUMNS + 20, 2)).unwrap();
        assert_eq!(metrics.columns.len(), MAX_COLUMNS);
        assert!(metrics.faded);
    }

    #[test]
    fn only_the_first_rows_are_drawn_and_a_short_result_is_not_a_strip() {
        assert_eq!(measure_result_table(&result(3, 1000)).unwrap().rows, MAX_ROWS);
        let short = measure_result_table(&result(3, 0)).unwrap();
        assert_eq!(short.rows, 0);
        assert_eq!(short.height, HEADER_HEIGHT + MIN_ROWS as f64 * ROW_HEIGHT);
    }

    #[test]
    fn a_wide_table_is_wider_than_it_is_high_and_a_narrow_one_is_not() {
        let wide = measure_result_table(&result(20, 5)).unwrap();
        assert!(wide.width > wide.height);
        let narrow = measure_result_table(&result(1, 40)).unwrap();
        assert!(narrow.width < narrow.height);
    }

    #[test]
    fn the_text_is_drawn_unless_a_policy_replaces_it_with_bars() {
        let result = result(3, 6);
        assert!(dark(&pixels(&result)) > 0, "the text of a table is dark");
        let _guard = redaction::enter(Rc::new(SkeletonPolicy::default()));
        assert_eq!(dark(&pixels(&result)), 0, "nothing of the text is left, only grey bars");
    }
}
