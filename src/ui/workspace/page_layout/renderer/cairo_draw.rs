//! Cairo drawing for page-layout pages.
//!
//! One drawing path serves PDF export, on-screen previews, thumbnails, and
//! printing so every output shows the same fonts, colors, and pagination.

use std::cell::RefCell;
use std::io::Write;
use std::rc::Rc;
use std::sync::{Mutex, MutexGuard};

use relm4::gtk::cairo;
use relm4::gtk::pango;

use crate::app_settings::TableTextStylePreference;
use crate::formatting::ColumnFormatter;
use crate::ui::workspace::page_layout::common::column_text::{body_cell_text, column_formatter};
use crate::image_support::{fit_image_to_frame, resolve_image_source};
use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, LineObjectV1, PageObjectKindV1, QueryResult,
    QueryTableColumnV1, QueryTableFrameObjectV1, RectV1, StrokeDashV1, StrokeV1, TextAlignmentV1,
    TextFrameObjectV1, TextRenderContextV1, TextStyleV1, WatermarkObjectV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::query_table::{
    MIN_COLUMN_WIDTH_POINTS, MIN_HEADER_HEIGHT_POINTS, MIN_ROW_HEIGHT_POINTS, QUERY_TABLE_FOOTER_HEIGHT_POINTS,
    QUERY_TABLE_ROW_HEIGHT_POINTS, paginate_query_table_columns,
    query_table_row_slice_count, query_table_rows_for_page_slice,
};
use crate::ui::workspace::page_layout::common::text_layout::{
    PangoTextLayoutSpec, build_pango_text_layout, pango_text_vertical_offset,
};
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};
use crate::ui::workspace::page_layout::renderer::pdf::{
    PdfExportError, current_date_text, current_generated_date_text, page_size_points,
};
use crate::ui::workspace::page_layout::renderer::redaction::{self, Align, Content, Treatment};

mod table_preview;
pub(crate) use table_preview::{TableMetrics, draw_result_table, measure_result_table};
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
};

/// Horizontal padding inside table cells in page points.
const TABLE_CELL_PADDING_POINTS: f64 = 4.0;
/// Default body text size for table cells in points.
const DEFAULT_TABLE_FONT_SIZE_POINTS: f64 = 10.0;
/// Default table text color.
const DEFAULT_TABLE_TEXT_COLOR: &str = "#111111";
/// Default header fill used when no custom header style is enabled.
const DEFAULT_TABLE_HEADER_FILL: &str = "#eef2f8";

/// A rasterized page ready to upload as a GTK texture.
#[derive(Clone, Debug)]
pub(crate) struct PageBitmapV1 {
    /// Pixel width of the bitmap.
    pub(crate) width: i32,
    /// Pixel height of the bitmap.
    pub(crate) height: i32,
    /// Row stride in bytes.
    pub(crate) stride: usize,
    /// Premultiplied native-endian ARGB32 pixel data.
    pub(crate) pixels: Vec<u8>,
    /// True when an image was drawn plainly because its rendering method was still being applied.
    pub(crate) incomplete: bool,
}

/// An RGBA color with channels in the range 0.0..=1.0.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rgba(f64, f64, f64, f64);

/// Parses `#rrggbb` or `#rrggbbaa` into a color.
fn parse_color(value: &str) -> Option<Rgba> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 && hex.len() != 8 {
        return None;
    }
    let channel = |range: std::ops::Range<usize>| {
        u8::from_str_radix(&hex[range], 16)
            .ok()
            .map(|value| f64::from(value) / 255.0)
    };
    Some(Rgba(
        channel(0..2)?,
        channel(2..4)?,
        channel(4..6)?,
        if hex.len() == 8 { channel(6..8)? } else { 1.0 },
    ))
}

/// Sets the cairo source color.
fn set_color(cr: &cairo::Context, color: Rgba) {
    cr.set_source_rgba(color.0, color.1, color.2, color.3);
}

/// Resolved rectangle in page points with a top-left origin.
#[derive(Clone, Copy, Debug)]
struct PointRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Converts a stored page rectangle into points.
fn rect_points(bounds: &RectV1) -> PointRect {
    PointRect {
        x: length_to_points(bounds.x),
        y: length_to_points(bounds.y),
        width: length_to_points(bounds.width),
        height: length_to_points(bounds.height),
    }
}

/// Creates a Pango context whose point sizes map one-to-one onto cairo user units.
fn text_context(cr: &cairo::Context) -> pango::Context {
    let context = pangocairo::functions::create_context(cr);
    pangocairo::functions::context_set_resolution(&context, 72.0);
    context
}

/// Returns the logical height of a layout in points.
fn layout_height_points(layout: &pango::Layout) -> f64 {
    let (_, logical) = layout.extents();
    f64::from(logical.height()) / f64::from(pango::SCALE)
}

/// Applies a stroke style to the cairo context.
fn apply_stroke(cr: &cairo::Context, stroke: &StrokeV1) -> bool {
    let Some(mut color) = parse_color(&stroke.color) else {
        return false;
    };
    color.3 *= f64::from(stroke.alpha) / 255.0;
    set_color(cr, color);
    let width = length_to_points(stroke.width).max(0.25);
    cr.set_line_width(width);
    match stroke.dash {
        StrokeDashV1::Solid => cr.set_dash(&[], 0.0),
        StrokeDashV1::Dashed => match stroke.dash_length.map(length_to_points) {
            // A chosen dash length keeps the default 4:3 proportion of dash to gap.
            Some(dash) if dash > 0.0 => cr.set_dash(&[dash, dash * 0.75], 0.0),
            _ => cr.set_dash(&[width * 4.0, width * 3.0], 0.0),
        },
        StrokeDashV1::Dotted => {
            cr.set_line_cap(cairo::LineCap::Round);
            cr.set_dash(&[0.1, width * 2.0], 0.0);
        }
    }
    true
}

/// Fills a rectangle with an optional color string.
fn fill_rect(cr: &cairo::Context, rect: PointRect, color: Option<&str>) {
    let Some(color) = color.and_then(parse_color) else {
        return;
    };
    set_color(cr, color);
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = cr.fill();
}

/// Strokes the border of a rectangle, inset so the full line width stays inside it.
fn stroke_rect(cr: &cairo::Context, rect: PointRect, stroke: &StrokeV1) {
    let _ = cr.save();
    if apply_stroke(cr, stroke) {
        let half = length_to_points(stroke.width).max(0.25) / 2.0;
        cr.rectangle(
            rect.x + half,
            rect.y + half,
            (rect.width - half * 2.0).max(0.0),
            (rect.height - half * 2.0).max(0.0),
        );
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

/// Draws text inside a rectangle with clipping and vertical centering.
fn draw_text_in_rect(
    cr: &cairo::Context,
    context: &pango::Context,
    text: &str,
    style: &TextStyleV1,
    rect: PointRect,
) {
    if text.is_empty() || rect.width <= 0.0 || rect.height <= 0.0 {
        return;
    }
    let layout = build_pango_text_layout(
        context,
        &PangoTextLayoutSpec {
            text: text.to_string(),
            width_points: rect.width,
            font_family: Some(style.font_family.clone()),
            font_size_pt: length_to_points(style.font_size).max(1.0),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            alignment: style.alignment,
            wrap: true,
            ellipsize: pango::EllipsizeMode::None,
        },
    );
    let offset = pango_text_vertical_offset(rect.height, layout_height_points(&layout));
    let _ = cr.save();
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    cr.clip();
    set_color(
        cr,
        parse_color(&style.color).unwrap_or(Rgba(0.07, 0.07, 0.07, 1.0)),
    );
    cr.move_to(rect.x, rect.y + offset);
    pangocairo::functions::show_layout(cr, &layout);
    let _ = cr.restore();
}

/// Returns the width in points that `text` takes in the given text style.
fn text_width_points(context: &pango::Context, text: &str, style: &TextStyleV1) -> f64 {
    let layout = build_pango_text_layout(
        context,
        &PangoTextLayoutSpec {
            text: text.to_string(),
            width_points: 1.0e6,
            font_family: Some(style.font_family.clone()),
            font_size_pt: length_to_points(style.font_size).max(1.0),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            alignment: TextAlignmentV1::Left,
            wrap: false,
            ellipsize: pango::EllipsizeMode::None,
        },
    );
    // The first line's extents ignore the layout width and alignment, so they are the text's own width.
    let Some(line) = layout.line_readonly(0) else {
        return 0.0;
    };
    let (_, logical) = line.extents();
    f64::from(logical.width()) / f64::from(pango::SCALE)
}

/// What a page number widget needs to number a page in either numbering style.
#[derive(Clone, Copy)]
pub(crate) struct PageNumbering {
    /// One-based grid row of the page, and how many rows there are: sheet numbering.
    pub(crate) row: usize,
    pub(crate) total_rows: usize,
    /// One-based position of the page in reading order, and how many pages there are.
    pub(crate) sequence: usize,
    pub(crate) total_sequence: usize,
}

/// Draws a text frame widget.
fn draw_text_frame(
    cr: &cairo::Context,
    context: &pango::Context,
    frame: &TextFrameObjectV1,
    bounds: &RectV1,
    numbering: PageNumbering,
    page_label: Option<&str>,
    page_set_name: &str,
    report_title: &str,
) {
    let rect = rect_points(bounds);
    fill_rect(cr, rect, frame.background_color.as_deref());
    let render_context = TextRenderContextV1 {
        page_label: page_label.map(str::to_string),
        page_set_name: Some(page_set_name.to_string()),
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number: numbering.row,
            total_pages: numbering.total_rows,
        sequence_number: numbering.sequence,
        total_sequence: numbering.total_sequence,
    };
    // The page set name shortens first, then the text around the number, then the number.
    let text = match frame.page_number_text(&render_context) {
        Some(parts) => parts.fit(rect.width, &|text| text_width_points(context, text, &frame.style)),
        None => frame.render_plain_text(&render_context),
    };
    draw_text_in_rect(cr, context, &text, &frame.style, rect);
    if let Some(border) = &frame.border {
        stroke_rect(cr, rect, border);
    }
}

/// Draws a current-date widget.
fn draw_current_date(
    cr: &cairo::Context,
    context: &pango::Context,
    current_date: &CurrentDateObjectV1,
    bounds: &RectV1,
) {
    let rect = rect_points(bounds);
    fill_rect(cr, rect, current_date.background_color.as_deref());
    let text = current_date_text(&current_date.format);
    draw_text_in_rect(cr, context, &text, &current_date.style, rect);
    if let Some(border) = &current_date.border {
        stroke_rect(cr, rect, border);
    }
}

/// Draws a line widget.
fn draw_line(cr: &cairo::Context, line: &LineObjectV1) {
    let _ = cr.save();
    if apply_stroke(cr, &line.stroke) {
        cr.move_to(
            length_to_points(line.start.x),
            length_to_points(line.start.y),
        );
        cr.line_to(length_to_points(line.end.x), length_to_points(line.end.y));
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

/// Draws an image widget, or a labeled placeholder when the image cannot be decoded.
fn draw_image(
    cr: &cairo::Context,
    context: &pango::Context,
    plan: &PageRenderPlanV1,
    frame: &ImageFrameObjectV1,
    bounds: &RectV1,
) {
    let rect = rect_points(bounds);
    fill_rect(cr, rect, frame.background_color.as_deref());
    // No image chosen yet: only the background shows, so the widget is otherwise transparent.
    if frame.source.is_unset() {
        return;
    }
    let Ok(cached) = crate::image_support::cached_image(
        &frame.source,
        &plan.attachments,
        plan.report_file_path.as_deref(),
    ) else {
        // Placeholder until a broken-link icon exists.
        draw_placeholder(cr, context, rect, "broken link");
        return;
    };
    let placement = fit_image_to_frame(
        frame.fit_mode,
        rect.width,
        rect.height,
        cached.width,
        cached.height,
    );
    if placement.width <= 0.0 || placement.height <= 0.0 {
        return;
    }
    let opacity = f64::from(frame.opacity_percent.min(100)) / 100.0;
    let source_key = crate::image_support::image_cache_key(&frame.source, plan.report_file_path.as_deref());
    let frame_rect = (rect.x, rect.y, rect.width, rect.height);
    if super::image_processing::paint_processed(cr, frame, &cached, &source_key, frame_rect, &placement, opacity) {
        return;
    }
    let surface = &super::image_processing::normal_surface(&cached, &placement);
    let (width, height) = (surface.width(), surface.height());

    let _ = cr.save();
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    cr.clip();
    cr.translate(rect.x + placement.x, rect.y + placement.y);
    cr.scale(
        placement.width / f64::from(width),
        placement.height / f64::from(height),
    );
    let pattern = cairo::SurfacePattern::create(surface);
    pattern.set_filter(cairo::Filter::Good);
    let _ = cr.set_source(&pattern);
    let _ = cr.paint_with_alpha(opacity);
    let _ = cr.restore();
}

/// Draws a gray labeled box for content that cannot be rendered.
fn draw_placeholder(cr: &cairo::Context, context: &pango::Context, rect: PointRect, label: &str) {
    fill_rect(cr, rect, Some("#e6e6e6"));
    stroke_rect(
        cr,
        rect,
        &StrokeV1 {
            color: "#888888".to_string(),
            ..StrokeV1::default()
        },
    );
    draw_text_in_rect(
        cr,
        context,
        label,
        &TextStyleV1 {
            alignment: TextAlignmentV1::Center,
            ..TextStyleV1::default()
        },
        rect,
    );
}

/// Draws a watermark widget, tiled when repeat is enabled.
fn draw_watermark(
    cr: &cairo::Context,
    context: &pango::Context,
    watermark: &WatermarkObjectV1,
    bounds: &RectV1,
) {
    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }
    let rect = rect_points(bounds);
    let font_size = length_to_points(watermark.style.font_size).max(1.0);
    let layout = build_pango_text_layout(
        context,
        &PangoTextLayoutSpec {
            text,
            width_points: 0.0,
            font_family: Some(watermark.style.font_family.clone()),
            font_size_pt: font_size,
            bold: watermark.style.bold,
            italic: watermark.style.italic,
            underline: watermark.style.underline,
            alignment: TextAlignmentV1::Left,
            wrap: false,
            ellipsize: pango::EllipsizeMode::None,
        },
    );
    layout.set_width(-1);
    let (_, logical) = layout.extents();
    let text_width = f64::from(logical.width()) / f64::from(pango::SCALE);
    let text_height = f64::from(logical.height()) / f64::from(pango::SCALE);
    let (step_x, step_y) = watermark_repeat_step(text_width.max(font_size), font_size);
    let positions = watermark_tile_positions(
        rect.width,
        rect.height,
        watermark.repeat,
        step_x,
        step_y,
        font_size,
    );
    // The font color's alpha is the watermark's opacity.
    let color = parse_color(&watermark.style.color).unwrap_or(Rgba(0.0, 0.0, 0.0, 1.0));
    if color.3 <= 0.0 {
        return;
    }

    let _ = cr.save();
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    cr.clip();
    set_color(cr, color);
    for tile in positions {
        let _ = cr.save();
        cr.translate(
            rect.x + rect.width / 2.0 + tile.x,
            rect.y + rect.height / 2.0 + tile.y,
        );
        cr.rotate((-45.0_f64).to_radians());
        cr.move_to(-text_width / 2.0, -text_height / 2.0);
        pangocairo::functions::show_layout(cr, &layout);
        let _ = cr.restore();
    }
    let _ = cr.restore();
}

/// Effective cell appearance after applying an optional custom style.
#[derive(Clone, Debug)]
struct CellAppearance {
    style: TextStyleV1,
    background: Option<String>,
}

/// Resolves the appearance for one header or body cell.
fn cell_appearance(
    preference: &TableTextStylePreference,
    header: bool,
    fallback_background: Option<&str>,
) -> CellAppearance {
    if !preference.enabled {
        return CellAppearance {
            style: TextStyleV1 {
                font_size: crate::state::LengthV1::points(DEFAULT_TABLE_FONT_SIZE_POINTS),
                bold: header,
                color: DEFAULT_TABLE_TEXT_COLOR.to_string(),
                ..TextStyleV1::default()
            },
            background: fallback_background.map(str::to_string),
        };
    }
    let custom = &preference.style;
    let default_style = TextStyleV1::default();
    CellAppearance {
        style: TextStyleV1 {
            font_family: custom
                .font_family
                .clone()
                .unwrap_or_else(|| default_style.font_family.clone()),
            font_size: crate::state::LengthV1::points(
                custom
                    .size_pt
                    .filter(|value| value.is_finite() && *value > 0.0)
                    .unwrap_or(DEFAULT_TABLE_FONT_SIZE_POINTS),
            ),
            bold: custom.bold,
            italic: custom.italic,
            underline: custom.underline,
            color: custom.text_color.clone(),
            alignment: custom.alignment,
        },
        background: Some(custom.background_color.clone()),
    }
}

/// Builds a reusable single-line layout for one table column style.
fn make_cell_layout(context: &pango::Context, style: &TextStyleV1, wrap: bool) -> pango::Layout {
    build_pango_text_layout(
        context,
        &PangoTextLayoutSpec {
            text: String::new(),
            width_points: 100.0,
            font_family: Some(style.font_family.clone()),
            font_size_pt: length_to_points(style.font_size).max(1.0),
            bold: style.bold,
            italic: style.italic,
            underline: style.underline,
            alignment: style.alignment,
            wrap,
            ellipsize: pango::EllipsizeMode::End,
        },
    )
}

/// Taken in turns by the threads that draw text to images. The library that draws it has one lock for all of its fonts,
/// taken again for every piece of text, and threads that fight over that one are slower together than one alone.
static TEXT_DRAWING: Mutex<()> = Mutex::new(());

/// Waits for this thread's turn to draw text to an image. The main thread never waits, and other kinds of output need
/// no turn.
fn text_drawing_turn(cr: &cairo::Context) -> Option<MutexGuard<'static, ()>> {
    (cr.target().type_() == cairo::SurfaceType::Image && !relm4::gtk::is_initialized_main_thread())
        .then(|| TEXT_DRAWING.lock().unwrap_or_else(std::sync::PoisonError::into_inner))
}

/// The text of a cell, laid out and ready to be drawn. Laying it out is what threads can do at the same time.
struct PreparedText {
    layout: pango::Layout,
    /// The part of the cell the text may be drawn in.
    rect: PointRect,
    /// How far below the top of `rect` the text starts.
    offset: f64,
    /// Whether some of the text would be outside `rect`.
    overflows: bool,
}

impl PreparedText {
    /// Lays out `text` in `rect` with `layout`, vertically centered.
    fn new(layout: pango::Layout, text: &str, rect: PointRect, wrap: bool) -> Option<Self> {
        if text.is_empty() || rect.width <= 0.0 {
            return None;
        }
        layout.set_text(text);
        // A wrapping layout may use as many lines as fit the cell; otherwise it stays on one line.
        layout.set_height(if wrap { (rect.height * f64::from(pango::SCALE)) as i32 } else { -1 });
        layout.set_width(crate::ui::workspace::page_layout::common::text_layout::pango_layout_width_units(rect.width));
        let (ink, logical) = layout.extents();
        let points = |units: i32| f64::from(units) / f64::from(pango::SCALE);
        let offset = pango_text_vertical_offset(rect.height, points(logical.height()));
        let overflows = points(ink.x()) < 0.0
            || points(ink.x() + ink.width()) > rect.width
            || offset + points(ink.y()) < 0.0
            || offset + points(ink.y() + ink.height()) > rect.height;
        Some(Self { layout, rect, offset, overflows })
    }

    /// Draws the text. Only text that needs it is clipped, which costs about as much as drawing it does.
    fn draw(&self, cr: &cairo::Context, color: Rgba) {
        let rect = self.rect;
        if self.overflows {
            let _ = cr.save();
            cr.rectangle(rect.x, rect.y, rect.width, rect.height);
            cr.clip();
        }
        set_color(cr, color);
        cr.move_to(rect.x, rect.y + self.offset);
        pangocairo::functions::show_layout(cr, &self.layout);
        if self.overflows {
            let _ = cr.restore();
        } else {
            cr.new_path();
        }
    }
}

/// How wide a character is taken to be in a tiny overview picture, and how high its bar is, as shares of the font size.
const OVERVIEW_CHARACTER: (f64, f64) = (0.5, 0.55);
/// How dark the bars in a tiny overview picture are: about as dark as text that small looks.
const OVERVIEW_OPACITY: f64 = 0.25;

/// Draws a bar about as long as `text` would be, for overview pictures in which text is too small to read. Nothing is
/// measured, so it takes next to no time.
fn draw_overview_bar(cr: &cairo::Context, layout: &pango::Layout, text: &str, color: Rgba, rect: PointRect) {
    let size = layout.font_description().map_or(DEFAULT_TABLE_FONT_SIZE_POINTS, |font| f64::from(font.size()) / f64::from(pango::SCALE));
    let widest = rect.width / (size * OVERVIEW_CHARACTER.0).max(0.1);
    let characters = text.chars().take(widest.ceil().max(1.0) as usize).count();
    let width = (characters as f64 * size * OVERVIEW_CHARACTER.0).min(rect.width);
    let height = (size * OVERVIEW_CHARACTER.1).min(rect.height);
    let x = match layout.alignment() {
        pango::Alignment::Right => rect.x + rect.width - width,
        pango::Alignment::Center => rect.x + (rect.width - width) / 2.0,
        _ => rect.x,
    };
    set_color(cr, Rgba(color.0, color.1, color.2, color.3 * OVERVIEW_OPACITY));
    cr.rectangle(x, rect.y + (rect.height - height) / 2.0, width, height);
    let _ = cr.fill();
}

/// Draws text with a prepared layout, clipped and vertically centered in a cell.
///
/// A preview that is being drawn under a redaction policy shows a placeholder bar of the same width in place of the
/// text, or nothing, as the policy says for `content`.
fn draw_cell_text(
    cr: &cairo::Context,
    layout: &pango::Layout,
    text: &str,
    color: Rgba,
    rect: PointRect,
    wrap: bool,
    content: Content,
) {
    if text.is_empty() || rect.width <= 0.0 {
        return;
    }
    match redaction::treatment(content) {
        Treatment::Show => {}
        Treatment::Hide => return,
        Treatment::Skeleton => {
            // The text is measured on one line, as wide as it is, and only then is the bar drawn.
            layout.set_text(text);
            layout.set_width(-1);
            layout.set_height(-1);
            let (_, logical) = layout.extents();
            let align = match layout.alignment() {
                pango::Alignment::Right => Align::Right,
                pango::Alignment::Center => Align::Center,
                _ => Align::Left,
            };
            if let Some(bar) = redaction::skeleton_bar(
                rect.x,
                rect.y,
                rect.width,
                rect.height,
                f64::from(logical.width()) / f64::from(pango::SCALE),
                f64::from(logical.height()) / f64::from(pango::SCALE),
                align,
            ) {
                redaction::draw_bar(cr, bar);
            }
            return;
        }
    }
    if super::image_processing::drawing_overview() {
        draw_overview_bar(cr, layout, text, color, rect);
    } else if let Some(text) = PreparedText::new(layout.clone(), text, rect, wrap) {
        text.draw(cr, color);
    }
}

/// Draws one query-table page slice.
fn draw_query_table(
    cr: &cairo::Context,
    context: &pango::Context,
    widget: &PageRenderWidgetV1,
    table: &QueryTableFrameObjectV1,
    query_result: Option<&QueryResult>,
    unassigned: Option<Option<&str>>,
) {
    let rect = rect_points(&widget.bounds);
    if let Some(placeholder) = unassigned {
        draw_unassigned_query_table(cr, context, rect, table, placeholder);
        return;
    }
    let columns = &table.table.columns;
    let fit = crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&table.table);
    let usable_width = (rect.width - fit.fixed).max(1.0);
    let column_slices = crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns_fit(columns, rect.width, fit);
    let column_page_count = column_slices.len().max(1);
    let row_page_count = query_result
        .map_or(1, |result| query_table_row_slice_count(result.rows.len(), fit.rows_height(rect.height)));
    let total_pages = column_page_count.saturating_mul(row_page_count).max(1);
    let page_index = widget.page_index.min(total_pages - 1);
    let column_index = page_index % column_page_count;
    let row_index = page_index / column_page_count;
    let page_columns = column_slices
        .get(column_index)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let page_rows = query_result
        .map(|result| query_table_rows_for_page_slice(&result.rows, fit.rows_height(rect.height), row_index))
        .unwrap_or_default();
    let visible_columns: Vec<&QueryTableColumnV1> =
        columns.iter().filter(|column| column.visible).collect();

    let _ = cr.save();
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    cr.clip();
    fill_rect(cr, rect, table.table.background_color.as_deref());

    let header_height = table.table.header_height.max(MIN_HEADER_HEIGHT_POINTS);
    let row_height = table.table.row_height.max(MIN_ROW_HEIGHT_POINTS);
    let borders = &table.table.borders;

    let mut cursor_x = rect.x + fit.fixed / 2.0;
    for column in page_columns {
        let width = column.width.max(MIN_COLUMN_WIDTH_POINTS).min(usable_width);
        let cell = PointRect {
            x: cursor_x,
            y: rect.y,
            width,
            height: header_height,
        };
        let appearance =
            cell_appearance(&column.header_style, true, Some(DEFAULT_TABLE_HEADER_FILL));
        fill_rect(cr, cell, appearance.background.as_deref());
        draw_cell_text(
            cr,
            &make_cell_layout(context, &appearance.style, true),
            &column.label,
            parse_color(&appearance.style.color).unwrap_or(Rgba(0.07, 0.07, 0.07, 1.0)),
            PointRect {
                x: cell.x + TABLE_CELL_PADDING_POINTS,
                width: (cell.width - TABLE_CELL_PADDING_POINTS * 2.0).max(1.0),
                ..cell
            },
            true,
            Content::HeaderCell,
        );
        cursor_x += width + fit.per_column;
    }
    let table_right = cursor_x - fit.per_column + fit.fixed / 2.0;
    if let Some(stroke) = &borders.header_body {
        draw_horizontal_rule(cr, rect.x, table_right, rect.y + header_height, stroke);
    }

    // Build one layout, appearance, source index and formatter per column and reuse them for
    // every row.
    let app_formats = crate::formatting::app_formats();
    let body_columns: Vec<(CellAppearance, pango::Layout, Rgba, usize, ColumnFormatter)> = page_columns
        .iter()
        .map(|column| {
            let appearance = cell_appearance(&column.body_style, false, None);
            let layout = make_cell_layout(context, &appearance.style, true);
            let color = parse_color(&appearance.style.color).unwrap_or(Rgba(0.07, 0.07, 0.07, 1.0));
            let visible_index = visible_columns
                .iter()
                .position(|candidate| std::ptr::eq(*candidate, *column))
                .unwrap_or(0);
            let formatter = column_formatter(&app_formats, column, visible_index, query_result);
            (appearance, layout, color, visible_index, formatter)
        })
        .collect();

    let inside = |cell: PointRect| PointRect {
        x: cell.x + TABLE_CELL_PADDING_POINTS,
        width: (cell.width - TABLE_CELL_PADDING_POINTS * 2.0).max(1.0),
        ..cell
    };
    let cell_at = |cell_x: f64, row_top: f64, column: &QueryTableColumnV1| PointRect {
        x: cell_x,
        y: row_top,
        width: column.width.max(MIN_COLUMN_WIDTH_POINTS).min(usable_width),
        height: row_height,
    };
    // Text that is drawn as it is is laid out for the whole table first, while other threads may draw, and drawn after.
    let as_it_is = redaction::treatment(Content::BodyCell) == Treatment::Show && !super::image_processing::drawing_overview();
    let mut prepared = Vec::new();
    if as_it_is {
        prepared.reserve(page_rows.len() * page_columns.len());
        for (index, row) in page_rows.iter().enumerate() {
            let row_top = rect.y + header_height + index as f64 * row_height;
            let mut cell_x = rect.x + fit.fixed / 2.0;
            for (column, (_, layout, _, visible_index, formatter)) in page_columns.iter().zip(body_columns.iter()) {
                let cell = cell_at(cell_x, row_top, column);
                let text = body_cell_text(column, *visible_index, row, formatter);
                prepared.push(PreparedText::new(layout.copy(), &text, inside(cell), true));
                cell_x += cell.width + fit.per_column;
            }
        }
    }
    let mut prepared = prepared.into_iter();
    let turn = text_drawing_turn(cr);
    let mut row_top = rect.y + header_height;
    for row in page_rows {
        let mut cell_x = rect.x + fit.fixed / 2.0;
        for (column, (appearance, layout, color, visible_index, formatter)) in
            page_columns.iter().zip(body_columns.iter())
        {
            let cell = cell_at(cell_x, row_top, column);
            fill_rect(cr, cell, appearance.background.as_deref());
            if !as_it_is {
                let text = body_cell_text(column, *visible_index, row, formatter);
                draw_cell_text(cr, layout, &text, *color, inside(cell), true, Content::BodyCell);
            } else if let Some(text) = prepared.next().flatten() {
                text.draw(cr, *color);
            }
            cell_x += cell.width + fit.per_column;
        }
        row_top += row_height;
        if let Some(stroke) = &borders.between_rows {
            draw_horizontal_rule(cr, rect.x, table_right, row_top, stroke);
        }
    }
    drop(turn);
    let table_bottom = row_top;
    if let Some(stroke) = &borders.between_columns {
        let mut edge = rect.x + fit.fixed / 2.0;
        for column in page_columns.iter().take(page_columns.len().saturating_sub(1)) {
            edge += column.width.max(MIN_COLUMN_WIDTH_POINTS).min(usable_width) + fit.per_column;
            draw_vertical_rule(cr, edge - fit.per_column / 2.0, rect.y, table_bottom, stroke);
        }
    }
    if let Some(stroke) = &borders.outer {
        let _ = cr.save();
        if apply_stroke(cr, stroke) {
            cr.rectangle(rect.x, rect.y, table_right - rect.x, table_bottom - rect.y);
            let _ = cr.stroke();
        }
        let _ = cr.restore();
    }
    let _ = cr.restore();
}

/// Creates a scratch Pango context for measuring text without a visible surface.
fn measuring_context() -> Option<pango::Context> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let cr = cairo::Context::new(&surface).ok()?;
    Some(text_context(&cr))
}

/// Returns the width one column needs to show its header and every row without clipping.
///
/// The result is clamped between the minimum column width and the table's usable width.
pub(crate) fn measure_column_fit_width(
    table: &QueryTableFrameObjectV1,
    table_width: f64,
    column_index: usize,
    query_result: Option<&QueryResult>,
) -> f64 {
    let fit = crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&table.table);
    let usable = (table_width - fit.fixed).max(MIN_COLUMN_WIDTH_POINTS);
    let Some(context) = measuring_context() else {
        return MIN_COLUMN_WIDTH_POINTS;
    };
    let Some(column) = table.table.columns.get(column_index) else {
        return MIN_COLUMN_WIDTH_POINTS;
    };
    let text_width = |layout: &pango::Layout, text: &str| -> f64 {
        layout.set_text(text);
        layout.set_width(-1);
        let (_, logical) = layout.extents();
        f64::from(logical.width()) / f64::from(pango::SCALE)
    };
    let header = cell_appearance(&column.header_style, true, Some(DEFAULT_TABLE_HEADER_FILL));
    let header_layout = make_cell_layout(&context, &header.style, false);
    let mut widest = text_width(&header_layout, &column.label);
    let body = cell_appearance(&column.body_style, false, None);
    let body_layout = make_cell_layout(&context, &body.style, false);
    let visible_index = table
        .table
        .columns
        .iter()
        .filter(|candidate| candidate.visible)
        .position(|candidate| std::ptr::eq(candidate, column))
        .unwrap_or(0);
    if let Some(result) = query_result {
        let formatter = column_formatter(&crate::formatting::app_formats(), column, visible_index, query_result);
        for row in &result.rows {
            let text = body_cell_text(column, visible_index, row, &formatter);
            widest = widest.max(text_width(&body_layout, &text));
        }
    }
    (widest + TABLE_CELL_PADDING_POINTS * 2.0 + 2.0).clamp(MIN_COLUMN_WIDTH_POINTS, usable)
}

/// Returns the tallest height any header cell needs when its text wraps at its column width.
///
/// The result stays between the minimum header height and what leaves room for one data row.
pub(crate) fn measure_header_fit_height(table: &QueryTableFrameObjectV1, table_height: f64) -> f64 {
    let max_height = max_header_height(table_height);
    let Some(context) = measuring_context() else {
        return MIN_HEADER_HEIGHT_POINTS;
    };
    let mut tallest = MIN_HEADER_HEIGHT_POINTS;
    for column in table.table.columns.iter().filter(|column| column.visible) {
        let header = cell_appearance(&column.header_style, true, Some(DEFAULT_TABLE_HEADER_FILL));
        let layout = make_cell_layout(&context, &header.style, true);
        layout.set_text(&column.label);
        layout.set_height(-1000);
        layout.set_ellipsize(pango::EllipsizeMode::None);
        layout.set_width(
            crate::ui::workspace::page_layout::common::text_layout::pango_layout_width_units(
                (column.width.max(MIN_COLUMN_WIDTH_POINTS) - TABLE_CELL_PADDING_POINTS * 2.0).max(1.0),
            ),
        );
        tallest = tallest.max(layout_height_points(&layout) + 4.0);
    }
    tallest.clamp(MIN_HEADER_HEIGHT_POINTS, max_height)
}

/// Returns the height every body row needs to show its text in full at the columns' current
/// widths, wrapping as the table draws it.
///
/// The rows measured are the ones sampled when column widths are fitted, so the same cells decide
/// every time. The result stays between the minimum row height and what leaves room for the header
/// and footer.
pub(crate) fn measure_row_fit_height(
    table: &QueryTableFrameObjectV1,
    table_height: f64,
    query_result: Option<&QueryResult>,
) -> f64 {
    let header_height = table.table.header_height.max(MIN_HEADER_HEIGHT_POINTS);
    let max_height = (table_height - header_height - QUERY_TABLE_FOOTER_HEIGHT_POINTS).max(MIN_ROW_HEIGHT_POINTS);
    let (Some(context), Some(result)) = (measuring_context(), query_result) else {
        return crate::state::DEFAULT_TABLE_ROW_HEIGHT_POINTS;
    };
    let visible_columns: Vec<&QueryTableColumnV1> = table.table.columns.iter().filter(|column| column.visible).collect();
    let mut tallest = MIN_ROW_HEIGHT_POINTS;
    let app_formats = crate::formatting::app_formats();
    for (visible_index, column) in visible_columns.iter().enumerate() {
        let formatter = column_formatter(&app_formats, column, visible_index, query_result);
        let body = cell_appearance(&column.body_style, false, None);
        let layout = make_cell_layout(&context, &body.style, true);
        layout.set_height(-1000);
        layout.set_ellipsize(pango::EllipsizeMode::None);
        layout.set_width(
            crate::ui::workspace::page_layout::common::text_layout::pango_layout_width_units(
                (column.width.max(MIN_COLUMN_WIDTH_POINTS) - TABLE_CELL_PADDING_POINTS * 2.0).max(1.0),
            ),
        );
        for index in crate::ui::workspace::table::sampled_row_indices(result.rows.len()) {
            let Some(row) = result.rows.get(index) else { continue };
            layout.set_text(&body_cell_text(column, visible_index, row, &formatter));
            tallest = tallest.max(layout_height_points(&layout) + 4.0);
        }
    }
    tallest.clamp(MIN_ROW_HEIGHT_POINTS, max_height)
}

/// Returns the tallest a header may be while one data row still fits in the table.
pub(crate) fn max_header_height(table_height: f64) -> f64 {
    (table_height - QUERY_TABLE_FOOTER_HEIGHT_POINTS - QUERY_TABLE_ROW_HEIGHT_POINTS)
        .max(MIN_HEADER_HEIGHT_POINTS)
}

/// Draws a query table that has no query: its background and outer border, and in the editor a
/// centred note.
fn draw_unassigned_query_table(
    cr: &cairo::Context,
    context: &pango::Context,
    rect: PointRect,
    table: &QueryTableFrameObjectV1,
    placeholder: Option<&str>,
) {
    let _ = cr.save();
    cr.rectangle(rect.x, rect.y, rect.width, rect.height);
    cr.clip();
    fill_rect(cr, rect, table.table.background_color.as_deref());
    if let Some(stroke) = &table.table.borders.outer {
        let _ = cr.save();
        if apply_stroke(cr, stroke) {
            cr.rectangle(rect.x, rect.y, rect.width, rect.height);
            let _ = cr.stroke();
        }
        let _ = cr.restore();
    }
    if let Some(text) = placeholder {
        draw_text_in_rect(
            cr,
            context,
            text,
            &TextStyleV1 {
                alignment: TextAlignmentV1::Center,
                color: "#888888".to_string(),
                ..TextStyleV1::default()
            },
            PointRect { y: rect.y + (rect.height / 2.0 - 8.0).max(0.0), height: 16.0_f64.min(rect.height), ..rect },
        );
    }
    let _ = cr.restore();
}

/// Draws one horizontal slice of a query table for the page editor canvas.
///
/// The editor uses the same drawing code as the preview, PDF, and print output
/// so what the user designs is what they get.
pub(crate) fn draw_query_table_for_editor(
    cr: &cairo::Context,
    object: &crate::state::PageObjectV1,
    table: &QueryTableFrameObjectV1,
    query_result: Option<&QueryResult>,
    unassigned: bool,
    page_index: usize,
    page_count: usize,
) {
    let widget = PageRenderWidgetV1 {
        object_id: object.id.clone(),
        z_index: object.z_index,
        kind: PageRenderWidgetKindV1::QueryTable,
        bounds: object.top_left_rect(),
        editable: true,
        source: std::sync::Arc::new(PageObjectKindV1::QueryTable(table.clone())),
        page_count,
        page_index,
    };
    let context = text_context(cr);
    draw_query_table(
        cr,
        &context,
        &widget,
        table,
        query_result,
        unassigned.then_some(Some("No query assigned")),
    );
}

/// Draws a horizontal rule between two x positions.
fn draw_horizontal_rule(cr: &cairo::Context, x1: f64, x2: f64, y: f64, stroke: &StrokeV1) {
    let _ = cr.save();
    if apply_stroke(cr, stroke) {
        cr.move_to(x1, y);
        cr.line_to(x2, y);
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

/// Draws a vertical rule between two y positions.
fn draw_vertical_rule(cr: &cairo::Context, x: f64, y1: f64, y2: f64, stroke: &StrokeV1) {
    let _ = cr.save();
    if apply_stroke(cr, stroke) {
        cr.move_to(x, y1);
        cr.line_to(x, y2);
        let _ = cr.stroke();
    }
    let _ = cr.restore();
}

/// Draws a text, date, watermark or line object with the same code the preview and PDF use.
///
/// Returns false for kinds the editor still draws itself (images and tables).
pub(crate) fn draw_simple_object_for_editor(
    cr: &cairo::Context,
    object: &crate::state::PageObjectV1,
    numbering: PageNumbering,
    page_label: Option<&str>,
    page_set_name: &str,
    report_title: &str,
) -> bool {
    let context = text_context(cr);
    let bounds = object.top_left_rect();
    let _ = cr.save();
    let drawn = match &object.kind {
        PageObjectKindV1::TextFrame(frame) => {
            draw_text_frame(cr, &context, frame, &bounds, numbering, page_label, page_set_name, report_title);
            true
        }
        PageObjectKindV1::CurrentDate(date) => {
            draw_current_date(cr, &context, date, &bounds);
            true
        }
        PageObjectKindV1::Watermark(watermark) => {
            draw_watermark(cr, &context, watermark, &bounds);
            true
        }
        PageObjectKindV1::Line(line) => {
            draw_line(cr, line);
            true
        }
        PageObjectKindV1::Chart(chart) => {
            super::chart_draw::draw_chart_for_editor(cr, &bounds, chart, super::chart_draw::ChartDrawQuality::Responsive);
            true
        }
        _ => false,
    };
    let _ = cr.restore();
    drawn
}

/// Draws one page of a render plan onto a cairo context whose units are points.
pub(crate) fn draw_page(cr: &cairo::Context, plan: &PageRenderPlanV1, page: &PageRenderPageV1) {
    let (page_width, page_height) = page_size_points(&page.page_setup);
    let context = text_context(cr);
    // Pages are numbered by grid row (`3`, or `3B` when the row has several pages).
    let positional = plan
        .pages
        .iter()
        .position(|candidate| std::ptr::eq(candidate, page))
        .unwrap_or(page.page_index)
        + 1;
    let page_number = if page.row_number > 0 { page.row_number } else { positional };
    let numbering = PageNumbering {
        row: page_number,
        total_rows: if plan.row_count() > 0 { plan.row_count() } else { plan.pages.len() },
        sequence: positional,
        total_sequence: plan.pages.len(),
    };
    // Only the column letters (the `B` of `3B`) are appended to the formatted row number.
    let letters = page.number_label.trim_start_matches(|c: char| c.is_ascii_digit());
    let page_label = (!letters.is_empty()).then_some(letters);

    let _ = cr.save();
    let background = page
        .page_setup
        .background_color
        .as_deref()
        .and_then(parse_color)
        .unwrap_or(Rgba(1.0, 1.0, 1.0, 1.0));
    set_color(cr, background);
    cr.rectangle(0.0, 0.0, page_width, page_height);
    let _ = cr.fill();
    let _ = cr.restore();

    let mut widgets: Vec<&PageRenderWidgetV1> = page.widgets.iter().collect();
    widgets.sort_by_key(|widget| widget.z_index);
    // When only part of the page is being drawn, widgets entirely outside it are skipped.
    let clip = cr.clip_extents().ok();
    for widget in widgets {
        if let Some((left, top, right, bottom)) = clip
            && widget.kind != PageRenderWidgetKindV1::Line
        {
            let bounds = rect_points(&widget.bounds);
            if bounds.x > right || bounds.x + bounds.width < left || bounds.y > bottom || bounds.y + bounds.height < top {
                continue;
            }
        }
        let _ = cr.save();
        match (&widget.kind, &*widget.source) {
            (PageRenderWidgetKindV1::TextFrame, PageObjectKindV1::TextFrame(frame)) => {
                draw_text_frame(
                    cr,
                    &context,
                    frame,
                    &widget.bounds,
                    numbering,
                    page_label,
                    &page.page_set_name,
                    &plan.report_title,
                );
            }
            (PageRenderWidgetKindV1::CurrentDate, PageObjectKindV1::CurrentDate(current_date)) => {
                draw_current_date(cr, &context, current_date, &widget.bounds);
            }
            (PageRenderWidgetKindV1::Line, PageObjectKindV1::Line(line)) => draw_line(cr, line),
            (PageRenderWidgetKindV1::ImageFrame, PageObjectKindV1::ImageFrame(frame)) => match redaction::treatment(Content::Picture) {
                Treatment::Show => draw_image(cr, &context, plan, frame, &widget.bounds),
                Treatment::Skeleton => {
                    let rect = rect_points(&widget.bounds);
                    redaction::draw_chart_skeleton(cr, rect.x, rect.y, rect.width, rect.height);
                }
                Treatment::Hide => {}
            },
            (PageRenderWidgetKindV1::Watermark, PageObjectKindV1::Watermark(watermark)) => {
                draw_watermark(cr, &context, watermark, &widget.bounds);
            }
            (PageRenderWidgetKindV1::Chart, PageObjectKindV1::Chart(chart)) => match redaction::treatment(Content::Chart) {
                Treatment::Show => super::chart_draw::draw_chart(
                    cr,
                    &widget.bounds,
                    chart,
                    super::chart_draw::ChartDrawQuality::Exact,
                    &|key| plan.query_results_by_query_id.get(key),
                ),
                // A chart's shape is its data, so the placeholder does not follow it.
                Treatment::Skeleton => {
                    let rect = rect_points(&widget.bounds);
                    redaction::draw_chart_skeleton(cr, rect.x, rect.y, rect.width, rect.height);
                }
                Treatment::Hide => {}
            },
            (PageRenderWidgetKindV1::QueryTable, PageObjectKindV1::QueryTable(table)) => {
                draw_query_table(
                    cr,
                    &context,
                    widget,
                    table,
                    plan.query_results_by_query_id.get(&table.query_key()),
                    table.query_uuid().is_none().then_some(None),
                );
            }
            _ => draw_placeholder(cr, &context, rect_points(&widget.bounds), "Widget"),
        }
        let _ = cr.restore();
    }
}

/// Collects PDF bytes written by cairo.
struct SharedBuffer(Rc<RefCell<Vec<u8>>>);

impl Write for SharedBuffer {
    fn write(&mut self, data: &[u8]) -> std::io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(data);
        Ok(data.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Converts a cairo error into the export error type.
fn export_error(error: impl std::fmt::Display) -> PdfExportError {
    PdfExportError {
        message: error.to_string(),
    }
}

/// What happens to a page while a PDF is written, as it is reported to an observer.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PdfPageEvent {
    /// Drawing the page (by its index in the plan) has begun.
    Started(usize),
    /// The page has been drawn.
    Finished(usize),
}

/// Renders the selected zero-based pages of a plan into PDF bytes.
///
/// Passing `None` exports every page. Page indexes outside the plan are ignored.
pub(crate) fn render_plan_pages_to_pdf(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
) -> Result<Vec<u8>, PdfExportError> {
    render_plan_pages_to_pdf_observed(plan, page_indexes, &|_| {}, &|| false)
}

/// Like [`render_plan_pages_to_pdf`], telling `observer` when each page begins and ends, and stopping with the
/// cancelled message before the next page once `should_stop` says so.
pub(crate) fn render_plan_pages_to_pdf_observed(
    plan: &PageRenderPlanV1,
    page_indexes: Option<&[usize]>,
    observer: &dyn Fn(PdfPageEvent),
    should_stop: &dyn Fn() -> bool,
) -> Result<Vec<u8>, PdfExportError> {
    let selected: Vec<(usize, &PageRenderPageV1)> = match page_indexes {
        None => plan.pages.iter().enumerate().collect(),
        Some(indexes) => indexes
            .iter()
            .filter_map(|index| plan.pages.get(*index).map(|page| (*index, page)))
            .collect(),
    };
    if selected.is_empty() {
        return Err(export_error("no pages selected for PDF export"));
    }

    let buffer = Rc::new(RefCell::new(Vec::new()));
    let (first_width, first_height) = page_size_points(&selected[0].1.page_setup);
    let surface = cairo::PdfSurface::for_stream(
        first_width,
        first_height,
        SharedBuffer(Rc::clone(&buffer)),
    )
    .map_err(export_error)?;
    // PDF 1.4 keeps page dictionaries readable and works with every viewer and printer driver.
    let _ = surface.restrict(cairo::PdfVersion::_1_4);
    if !plan.report_title.trim().is_empty() {
        let _ = surface.set_metadata(cairo::PdfMetadata::Title, plan.report_title.trim());
    }
    if let Some(author) = plan.document_info.author.as_deref().filter(|text| !text.trim().is_empty()) {
        let _ = surface.set_metadata(cairo::PdfMetadata::Author, author.trim());
    }
    if let Some(subject) = plan.document_info.subject.as_deref().filter(|text| !text.trim().is_empty()) {
        let _ = surface.set_metadata(cairo::PdfMetadata::Subject, subject.trim());
    }
    {
        let cr = cairo::Context::new(&surface).map_err(export_error)?;
        for (index, page) in selected {
            if should_stop() {
                return Err(export_error(crate::export::progress::CANCELLED_MESSAGE));
            }
            observer(PdfPageEvent::Started(index));
            let (width, height) = page_size_points(&page.page_setup);
            surface.set_size(width, height).map_err(export_error)?;
            draw_page(&cr, plan, page);
            cr.show_page().map_err(export_error)?;
            observer(PdfPageEvent::Finished(index));
        }
    }
    surface.finish();
    drop(surface);
    let bytes = buffer.borrow().clone();
    Ok(bytes)
}

/// Rasterizes one page to a bitmap that is `width_px` wide.
pub(crate) fn render_page_bitmap(
    plan: &PageRenderPlanV1,
    page_index: usize,
    width_px: f64,
) -> Result<PageBitmapV1, String> {
    let page = plan
        .pages
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} is out of range"))?;
    let (page_width, page_height) = page_size_points(&page.page_setup);
    let scale = width_px / page_width;
    let width = width_px.round().max(1.0) as i32;
    let height = (page_height * scale).round().max(1.0) as i32;
    render_page_rect(plan, page_index, scale, (0, 0, width, height))
}

/// Rasterizes one rectangle of a page, given in pixels of the page drawn at `scale` pixels per
/// point. The page is positioned so the rectangle's top-left corner lands at the bitmap's origin.
///
/// Only the part inside the rectangle is drawn, so a small piece of a huge, zoomed-in page costs
/// little time and memory.
pub(crate) fn render_page_rect(
    plan: &PageRenderPlanV1,
    page_index: usize,
    scale: f64,
    rect: (i32, i32, i32, i32),
) -> Result<PageBitmapV1, String> {
    render_page_rect_in_mode(plan, page_index, scale, rect, super::image_processing::bitmap_mode())
}

/// Rasterizes one page as a small overview picture `width_px` wide, without applying image
/// rendering methods and with bars in place of the text of tables, which nobody can see at that size.
pub(crate) fn render_page_thumbnail(
    plan: &PageRenderPlanV1,
    page_index: usize,
    width_px: f64,
) -> Result<PageBitmapV1, String> {
    let page = plan
        .pages
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} is out of range"))?;
    let (page_width, page_height) = page_size_points(&page.page_setup);
    let scale = width_px / page_width;
    let width = width_px.round().max(1.0) as i32;
    let height = (page_height * scale).round().max(1.0) as i32;
    render_page_rect_in_mode(plan, page_index, scale, (0, 0, width, height), super::image_processing::ImageRenderMode::Overview)
}

/// Rasterizes one page like [`render_page_bitmap`], with a copy of it `overview_px` wide made from the finished pixels.
pub(crate) fn render_page_with_overview(
    plan: &PageRenderPlanV1,
    page_index: usize,
    width_px: f64,
    overview_px: Option<u32>,
) -> Result<(PageBitmapV1, Option<PageBitmapV1>), String> {
    let page = plan
        .pages
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} is out of range"))?;
    let (page_width, page_height) = page_size_points(&page.page_setup);
    let scale = width_px / page_width;
    let size = (0, 0, width_px.round().max(1.0) as i32, (page_height * scale).round().max(1.0) as i32);
    let (surface, incomplete) = draw_page_rect(plan, page_index, scale, size, super::image_processing::bitmap_mode())?;
    // An overview is for keeps, so one with an unfinished image in it is not made.
    let overview = overview_px.filter(|_| !incomplete).and_then(|width| shrunk_copy(&surface, width));
    Ok((bitmap_of(surface, incomplete)?, overview))
}

/// A copy of a picture that is `width_px` wide. Nothing comes back for a picture that is not wider than that.
fn shrunk_copy(surface: &cairo::ImageSurface, width_px: u32) -> Option<PageBitmapV1> {
    let factor = f64::from(width_px) / f64::from(surface.width());
    if factor >= 1.0 {
        return None;
    }
    let height = (f64::from(surface.height()) * factor).round().max(1.0) as i32;
    let small = cairo::ImageSurface::create(cairo::Format::ARgb32, width_px as i32, height).ok()?;
    {
        let cr = cairo::Context::new(&small).ok()?;
        cr.scale(factor, f64::from(height) / f64::from(surface.height()));
        cr.set_source_surface(surface, 0.0, 0.0).ok()?;
        cr.source().set_filter(cairo::Filter::Good);
        // The edges are the page's own, not mixed with the nothing around it.
        cr.source().set_extend(cairo::Extend::Pad);
        cr.paint().ok()?;
    }
    bitmap_of(small, false).ok()
}

fn render_page_rect_in_mode(
    plan: &PageRenderPlanV1,
    page_index: usize,
    scale: f64,
    rect: (i32, i32, i32, i32),
    mode: super::image_processing::ImageRenderMode,
) -> Result<PageBitmapV1, String> {
    let (surface, incomplete) = draw_page_rect(plan, page_index, scale, rect, mode)?;
    bitmap_of(surface, incomplete)
}

/// Sets how text is drawn in the picture of a page.
fn use_picture_text(cr: &cairo::Context) {
    if let Ok(mut options) = cairo::FontOptions::new() {
        // Smoothed in grey, all text looks the same wherever it is on the page, and has no color fringes when the
        // picture is resized.
        options.set_antialias(cairo::Antialias::Gray);
        // Rows are rarely on whole pixels. Letters fitted to the pixels would be lower in some rows than in others.
        options.set_hint_style(cairo::HintStyle::None);
        cr.set_font_options(&options);
    }
}

/// Draws one rectangle of a page, and says whether an image in it was still being processed.
fn draw_page_rect(
    plan: &PageRenderPlanV1,
    page_index: usize,
    scale: f64,
    (x, y, width, height): (i32, i32, i32, i32),
    mode: super::image_processing::ImageRenderMode,
) -> Result<(cairo::ImageSurface, bool), String> {
    let page = plan
        .pages
        .get(page_index)
        .ok_or_else(|| format!("page index {page_index} is out of range"))?;
    let _mode = super::image_processing::enter_mode(mode);
    let _ = super::image_processing::take_deferred_flag();
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width.max(1), height.max(1))
        .map_err(|error| error.to_string())?;
    {
        let cr = cairo::Context::new(&surface).map_err(|error| error.to_string())?;
        use_picture_text(&cr);
        cr.translate(-f64::from(x), -f64::from(y));
        cr.scale(scale, scale);
        draw_page(&cr, plan, page);
    }
    Ok((surface, super::image_processing::take_deferred_flag()))
}

/// The pixels of a finished picture, which can go to another thread.
pub(super) fn bitmap_of(mut surface: cairo::ImageSurface, incomplete: bool) -> Result<PageBitmapV1, String> {
    surface.flush();
    let (width, height, stride) = (surface.width(), surface.height(), surface.stride() as usize);
    let pixels = surface
        .data()
        .map_err(|error| error.to_string())?
        .to_vec();
    Ok(PageBitmapV1 {
        width,
        height,
        stride,
        pixels,
        incomplete,
    })
}

/// Counts the pages in a PDF produced by cairo.
#[cfg(test)]
pub(crate) fn pdf_page_count(bytes: &[u8]) -> usize {
    String::from_utf8_lossy(bytes).matches("/Type /Page %").count()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms text width is measured in points and grows with the text.
    #[test]
    fn text_width_grows_with_the_text() {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 10, 10).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        let context = text_context(&cr);
        let style = TextStyleV1::default();
        let short = text_width_points(&context, "Page 1", &style);
        let long = text_width_points(&context, &"Page 1 ".repeat(20), &style);
        eprintln!("short {short} long {long}");
        assert!(short > 5.0 && short < 100.0, "{short}");
        assert!(long > short * 10.0, "{long}");
    }

    /// Confirms a long page number text is shortened to the frame width.
    #[test]
    fn long_page_number_text_is_shortened_to_the_frame() {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 10, 10).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        let context = text_context(&cr);
        let frame = TextFrameObjectV1::page_number(
            "Page ",
            " of the whole quarterly report, including every continuation page, appendix and supporting schedule that follows it onward",
            crate::state::PageNumberFormatV1::Decimal,
        )
        .with_page_set_name(true);
        let render_context = TextRenderContextV1 {
            report_title: String::new(),
            generated_date: String::new(),
            page_number: 9999,
            total_pages: 9999,
            sequence_number: 9999,
            total_sequence: 9999,
            page_label: Some("A".to_string()),
            page_set_name: Some("US Letter, portrait".to_string()),
        };
        let parts = frame.page_number_text(&render_context).unwrap();
        let fitted = parts.fit(540.0, &|text| text_width_points(&context, text, &frame.style));
        eprintln!("full {} -> {fitted} ({})", text_width_points(&context, &parts.full(), &frame.style), text_width_points(&context, &fitted, &frame.style));
        assert!(text_width_points(&context, &fitted, &frame.style) <= 540.0);
        assert!(fitted.contains(&format!("{}A", crate::locale_format::format_count(9999))));
    }

    /// Confirms an empty page selection is reported instead of producing an empty PDF.
    #[test]
    fn pdf_export_rejects_an_empty_page_selection() {
        let plan = PageRenderPlanV1 {
            report_title: "Empty".to_string(),
            document_info: Default::default(),
            assets: Default::default(),
            attachments: Default::default(),
            report_file_path: None,
            query_results_by_query_id: Default::default(),
            pages: Vec::new(),
        };

        assert!(render_plan_pages_to_pdf(&plan, None).is_err());
    }

    /// Confirms the color parser accepts six- and eight-digit hex values only.
    #[test]
    fn parse_color_accepts_rgb_and_rgba_hex() {
        assert_eq!(parse_color("#ff0000"), Some(Rgba(1.0, 0.0, 0.0, 1.0)));
        assert_eq!(parse_color("#00000080").map(|color| color.3 > 0.49), Some(true));
        assert_eq!(parse_color("red"), None);
        assert_eq!(parse_color("#12345"), None);
    }
}
