use std::path::Path;
use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::image_support::{decoded_image_to_cairo_surface, fit_image_to_frame, resolve_image_source};
use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, LengthV1, PageFrameV1,
    PageObjectKindV1, PageObjectV1, PageSetupV1, QueryResult, RectV1, ReportAttachmentsV1,
    TextAlignmentV1, TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1, TextStyleV1,
    WatermarkObjectV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::color::parse_hex_color;
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};

use crate::ui::workspace::page_layout::editor::{EditorBehaviorState, EditorViewportState};
use crate::ui::workspace::page_layout::editor::widgets::query_table::{
    draw_query_table_widget, page_continuation_count,
};

const PAGE_SHADOW_OFFSET_PX: f64 = 8.0;
const CONTINUATION_PAGE_GAP_PX: f64 = 28.0;
const MIN_ZOOM: f64 = 0.10;

/// Draws the current page shell, page contents, and selected-object outline in editor coordinates.
pub(crate) fn draw_page(
    context: &gtk::cairo::Context,
    page_width: f64,
    page_height: f64,
    objects: &[PageObjectV1],
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    selected_object_id: Option<&str>,
    report_title: &str,
    query_result: Option<&QueryResult>,
    zoom: f64,
    page_index: usize,
    page_count: usize,
) {
    draw_page_shell(context, page_width, page_height);
    draw_page_objects(
        context,
        objects,
        attachments,
        report_file_path,
        selected_object_id,
        report_title,
        query_result,
        zoom,
        page_index,
        page_count,
    );
}

/// Draws the paper background and shadow for the editor canvas.
pub(crate) fn draw_page_shell(context: &gtk::cairo::Context, page_width: f64, page_height: f64) {
    context.set_source_rgba(0.0, 0.0, 0.0, 0.18);
    context.rectangle(
        PAGE_SHADOW_OFFSET_PX,
        PAGE_SHADOW_OFFSET_PX,
        page_width,
        page_height,
    );
    let _ = context.fill();

    context.set_source_rgb(1.0, 1.0, 1.0);
    context.rectangle(0.0, 0.0, page_width, page_height);
    let _ = context.fill_preserve();
    context.set_source_rgb(0.70, 0.70, 0.70);
    context.set_line_width(1.0);
    let _ = context.stroke();
}

/// Draws visible page objects and their editor selection outline.
pub(crate) fn draw_page_objects(
    context: &gtk::cairo::Context,
    objects: &[PageObjectV1],
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    selected_object_id: Option<&str>,
    report_title: &str,
    query_result: Option<&QueryResult>,
    zoom: f64,
    page_index: usize,
    page_count: usize,
) {
    for object in ordered_page_objects_for_draw(objects, selected_object_id, page_index) {
        let rect = object.top_left_rect();
        if let PageObjectKindV1::TextFrame(text_frame) = &object.kind {
            draw_text_frame(context, &rect, text_frame, report_title);
        } else if let PageObjectKindV1::CurrentDate(current_date) = &object.kind {
            draw_current_date(context, &rect, current_date);
        } else if let PageObjectKindV1::Watermark(watermark) = &object.kind {
            draw_watermark(context, &rect, watermark);
        } else if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            draw_image_frame(
                context,
                &rect,
                image_frame,
                attachments,
                report_file_path,
            );
        }

        let selected = selected_object_id == Some(object.id.as_str());
        if selected {
            context.set_source_rgba(0.20, 0.72, 1.0, 0.22);
        } else {
            context.set_source_rgba(0.55, 0.55, 0.55, 0.16);
        }
        context.rectangle(
            length_to_points(rect.x),
            length_to_points(rect.y),
            length_to_points(rect.width),
            length_to_points(rect.height),
        );
        let _ = context.fill_preserve();
        if selected {
            context.set_source_rgb(0.10, 0.65, 1.0);
            context.set_line_width(2.2);
        } else {
            context.set_source_rgb(0.45, 0.45, 0.45);
            context.set_line_width(1.5);
        }
        let _ = context.stroke();
        if selected {
            draw_resize_handles(context, &rect, zoom);
        }
        if let PageObjectKindV1::QueryTable(query_table) = &object.kind {
            draw_query_table_widget(
                context,
                object,
                query_table,
                query_result,
                page_index,
                page_count,
            );
        }
    }
}

/// Updates the drawing area size so continuation pages remain reachable by scrolling.
pub(crate) fn update_editor_canvas_extent(
    area: &gtk::DrawingArea,
    page_width: f64,
    page_height: f64,
    objects: &[PageObjectV1],
) {
    let continuation_pages = page_continuation_count(objects, page_width);
    let content_width = (page_width + CONTINUATION_PAGE_GAP_PX) * continuation_pages as f64;
    let content_height = page_height + PAGE_SHADOW_OFFSET_PX;
    area.set_content_width(content_width.ceil() as i32);
    area.set_content_height(content_height.ceil() as i32);
}

/// Draws the editor page, object frames, and current selection using viewport state.
pub(crate) fn draw_editor_view(
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    report_title: &str,
    query_result: Option<&QueryResult>,
    behavior_state: &EditorBehaviorState,
) {
    let mut state = state.borrow_mut();
    state.fit_page_if_needed(f64::from(width), f64::from(height));
    let zoom = state.zoom;
    let pan_x = state.pan_x;
    let pan_y = state.pan_y;
    let page_width = state.page_width;
    let page_height = state.page_height;
    let page_setup = state.page_setup.clone();
    let selected_object_id = state.selected_object_id.clone();
    let drag_snap_point = state.drag_snap_point;
    let selected_origin_point = selected_object_origin_point(objects, selected_object_id.as_deref());
    drop(state);

    let continuation_pages = page_continuation_count(objects, page_width);
    let page_stride = page_width + CONTINUATION_PAGE_GAP_PX;
    for page_index in 0..continuation_pages {
        let _ = context.save();
        context.translate(pan_x + page_stride * page_index as f64, pan_y);
        context.scale(zoom, zoom);
        if behavior_state.show_grid_overlay {
            draw_grid_overlay(context, page_width, page_height, &page_setup);
        }
        draw_margin_guides(context, page_width, page_height, &page_setup);
            draw_page(
                context,
                page_width,
                page_height,
                objects,
                attachments,
                report_file_path,
                selected_object_id.as_deref(),
                report_title,
                query_result,
                zoom,
                page_index,
                continuation_pages,
            );
        if page_index == 0 {
            if let Some((snap_x, snap_y)) = drag_snap_point {
                draw_crosshair(context, snap_x, snap_y, zoom);
            } else if let Some((origin_x, origin_y)) = selected_origin_point {
                draw_crosshair(context, origin_x, origin_y, zoom);
            }
        }
        if page_index > 0 {
            context.set_source_rgba(1.0, 1.0, 1.0, 0.26);
            context.rectangle(0.0, 0.0, page_width, page_height);
            let _ = context.fill();
        }
        let _ = context.restore();
    }
}

/// Draws square resize handles around the selected object.
fn draw_resize_handles(context: &gtk::cairo::Context, rect: &RectV1, zoom: f64) {
    let handle_size = handle_size_points(zoom);
    for (x, y) in resize_handle_centers(rect) {
        context.set_source_rgb(1.0, 1.0, 1.0);
        context.rectangle(
            x - handle_size / 2.0,
            y - handle_size / 2.0,
            handle_size,
            handle_size,
        );
        let _ = context.fill_preserve();
        context.set_source_rgb(0.10, 0.65, 1.0);
        context.set_line_width(1.0 / zoom.max(MIN_ZOOM));
        let _ = context.stroke();
    }
}

/// Draws a text frame using its saved font, color, and alignment settings.
fn draw_text_frame(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
) {
    draw_text_frame_background(context, rect, text_frame);
    let text = text_frame.render_plain_text(&TextRenderContextV1 {
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number: 1,
    });
    if text.is_empty() {
        return;
    }

    let _ = context.save();
    if matches!(text_frame.overflow, TextOverflowModeV1::Clip) {
        context.rectangle(
            length_to_points(rect.x),
            length_to_points(rect.y),
            length_to_points(rect.width),
            length_to_points(rect.height),
        );
        context.clip();
    }

    apply_text_style(context, &text_frame.style, 1.0);
    let extents = context.text_extents(&text).ok();
    let text_width = extents.as_ref().map(|extents| extents.width()).unwrap_or(0.0);
    let text_height = extents
        .as_ref()
        .map(|extents| extents.height())
        .unwrap_or(length_to_points(text_frame.style.font_size));
    let x = aligned_text_x(
        length_to_points(rect.x),
        length_to_points(rect.width),
        text_width,
        text_frame.style.alignment,
    );
    let y = length_to_points(rect.y) + ((length_to_points(rect.height) - text_height) / 2.0).max(0.0)
        + text_height;
    context.move_to(x, y);
    let _ = context.show_text(&text);
    if text_frame.style.underline {
        context.set_line_width((length_to_points(text_frame.style.font_size) / 14.0).max(0.75));
        context.move_to(x, y + 2.0);
        context.line_to(x + text_width, y + 2.0);
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_text_frame_border(context, rect, text_frame);
}

/// Draws one current-date object using its saved font and date format.
fn draw_current_date(context: &gtk::cairo::Context, rect: &RectV1, current_date: &CurrentDateObjectV1) {
    draw_current_date_background(context, rect, current_date);
    let text = current_date_text(&current_date.format);
    if text.is_empty() {
        return;
    }

    let _ = context.save();
    if matches!(current_date.overflow, TextOverflowModeV1::Clip) {
        context.rectangle(
            length_to_points(rect.x),
            length_to_points(rect.y),
            length_to_points(rect.width),
            length_to_points(rect.height),
        );
        context.clip();
    }

    apply_text_style(context, &current_date.style, 1.0);
    let extents = context.text_extents(&text).ok();
    let text_width = extents.as_ref().map(|extents| extents.width()).unwrap_or(0.0);
    let text_height = extents
        .as_ref()
        .map(|extents| extents.height())
        .unwrap_or(length_to_points(current_date.style.font_size));
    let x = aligned_text_x(
        length_to_points(rect.x),
        length_to_points(rect.width),
        text_width,
        current_date.style.alignment,
    );
    let y = length_to_points(rect.y) + ((length_to_points(rect.height) - text_height) / 2.0).max(0.0)
        + text_height;
    context.move_to(x, y);
    let _ = context.show_text(&text);
    if current_date.style.underline {
        context.set_line_width((length_to_points(current_date.style.font_size) / 14.0).max(0.75));
        context.move_to(x, y + 2.0);
        context.line_to(x + text_width, y + 2.0);
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_current_date_border(context, rect, current_date);
}

/// Draws one watermark object as a large faint diagonal overlay.
fn draw_watermark(context: &gtk::cairo::Context, rect: &RectV1, watermark: &WatermarkObjectV1) {
    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }

    let _ = context.save();
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    context.clip();

    let center_x = length_to_points(rect.x) + (length_to_points(rect.width) / 2.0);
    let center_y = length_to_points(rect.y) + (length_to_points(rect.height) / 2.0);
    context.translate(center_x, center_y);
    context.rotate((-45.0_f64).to_radians());
    apply_text_style(context, &watermark.style, 1.0);
    let opacity = f64::from(watermark.opacity_percent.min(100)) / 100.0;
    let (red, green, blue, alpha) =
        parse_hex_color(&watermark.style.color).unwrap_or((0.12, 0.13, 0.14, 1.0));
    context.set_source_rgba(red, green, blue, alpha * opacity);
    let extents = context.text_extents(&text).ok();
    let text_width = extents.as_ref().map(|extents| extents.width()).unwrap_or(0.0);
    let text_height = extents
        .as_ref()
        .map(|extents| extents.height())
        .unwrap_or(length_to_points(watermark.style.font_size));
    let font_size = length_to_points(watermark.style.font_size);
    let (step_x, step_y) = watermark_repeat_step(text_width.max(font_size), font_size);
    for tile in watermark_tile_positions(
        length_to_points(rect.width),
        length_to_points(rect.height),
        watermark.repeat,
        step_x,
        step_y,
        font_size,
    ) {
        context.move_to(tile.x - (text_width / 2.0), tile.y + (text_height / 2.0));
        let _ = context.show_text(&text);
    }
    let _ = context.restore();
}

/// Draws one image widget in editor coordinates using the embedded asset map.
fn draw_image_frame(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    image_frame: &ImageFrameObjectV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) {
    if let Some(color) = &image_frame.background_color
        && let Some((red, green, blue, _alpha)) = parse_hex_color(color)
    {
        context.set_source_rgb(red, green, blue);
        context.rectangle(
            length_to_points(rect.x),
            length_to_points(rect.y),
            length_to_points(rect.width),
            length_to_points(rect.height),
        );
        let _ = context.fill();
    }

    let Ok(decoded) = resolve_image_source(&image_frame.source, attachments, report_file_path) else {
        return;
    };
    let Ok(surface) = decoded_image_to_cairo_surface(&decoded) else {
        return;
    };

    let placement = fit_image_to_frame(
        image_frame.fit_mode,
        length_to_points(rect.width),
        length_to_points(rect.height),
        decoded.width,
        decoded.height,
    );
    if placement.width <= 0.0 || placement.height <= 0.0 {
        return;
    }

    let opacity = f64::from(image_frame.opacity_percent.min(100)) / 100.0;
    let _ = context.save();
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    context.clip();
    context.translate(
        length_to_points(rect.x) + placement.x,
        length_to_points(rect.y) + placement.y,
    );
    context.scale(
        placement.width / decoded.width.max(1) as f64,
        placement.height / decoded.height.max(1) as f64,
    );
    let _ = context.set_source_surface(&surface, 0.0, 0.0);
    let _ = context.paint_with_alpha(opacity);
    let _ = context.restore();

    context.set_source_rgba(0.45, 0.45, 0.45, 0.8);
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    let _ = context.stroke();
}

/// Draws the optional background fill for a text frame.
fn draw_text_frame_background(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
) {
    let Some(color) = text_frame.background_color.as_deref() else {
        return;
    };
    let Some((red, green, blue, alpha)) = parse_hex_color(color) else {
        return;
    };
    let _ = context.save();
    context.set_source_rgba(red, green, blue, alpha);
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    let _ = context.fill();
    let _ = context.restore();
}

/// Draws the optional text frame border.
fn draw_text_frame_border(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
) {
    let Some(border) = text_frame.border.as_ref() else {
        return;
    };
    let (red, green, blue, _) = parse_hex_color(&border.color).unwrap_or((0.0, 0.0, 0.0, 1.0));
    let _ = context.save();
    context.set_source_rgba(red, green, blue, f64::from(border.alpha) / 255.0);
    context.set_line_width(length_to_points(border.width).max(0.5));
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    let _ = context.stroke();
    let _ = context.restore();
}

/// Draws the optional background fill for a current-date object.
fn draw_current_date_background(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    current_date: &CurrentDateObjectV1,
) {
    let Some(color) = current_date.background_color.as_deref() else {
        return;
    };
    let Some((red, green, blue, alpha)) = parse_hex_color(color) else {
        return;
    };
    let _ = context.save();
    context.set_source_rgba(red, green, blue, alpha);
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    let _ = context.fill();
    let _ = context.restore();
}

/// Draws the optional current-date border.
fn draw_current_date_border(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    current_date: &CurrentDateObjectV1,
) {
    let Some(border) = current_date.border.as_ref() else {
        return;
    };
    let (red, green, blue, _) = parse_hex_color(&border.color).unwrap_or((0.0, 0.0, 0.0, 1.0));
    let _ = context.save();
    context.set_source_rgba(red, green, blue, f64::from(border.alpha) / 255.0);
    context.set_line_width(length_to_points(border.width).max(0.5));
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    let _ = context.stroke();
    let _ = context.restore();
}

/// Applies text style values to a Cairo context before drawing text.
fn apply_text_style(context: &gtk::cairo::Context, style: &TextStyleV1, scale: f64) {
    let slant = if style.italic {
        gtk::cairo::FontSlant::Italic
    } else {
        gtk::cairo::FontSlant::Normal
    };
    let weight = if style.bold {
        gtk::cairo::FontWeight::Bold
    } else {
        gtk::cairo::FontWeight::Normal
    };
    context.select_font_face(&style.font_family, slant, weight);
    context.set_font_size((length_to_points(style.font_size) * scale).max(1.0));
    let (red, green, blue, alpha) =
        parse_hex_color(&style.color).unwrap_or((0.12, 0.13, 0.14, 1.0));
    context.set_source_rgba(red, green, blue, alpha);
}

/// Returns the baseline x position for one aligned line of text.
fn aligned_text_x(x: f64, width: f64, text_width: f64, alignment: TextAlignmentV1) -> f64 {
    match alignment {
        TextAlignmentV1::Left => x + 2.0,
        TextAlignmentV1::Center => x + ((width - text_width) / 2.0).max(0.0),
        TextAlignmentV1::Right => x + (width - text_width - 2.0).max(0.0),
    }
}

/// Returns the current generated date text used by preview-only page rendering.
fn current_generated_date_text() -> String {
    let Ok(now) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    now.format("%Y-%m-%d %H:%M")
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Returns the current date text formatted from an optional saved format string.
fn current_date_text(format: &Option<String>) -> String {
    let Ok(date_time) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    let format = format.as_deref().unwrap_or("%Y-%m-%d %H:%M");
    date_time
        .format(format)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Returns the page objects in the order they should be painted in the editor.
pub(crate) fn ordered_page_objects_for_draw<'a>(
    objects: &'a [PageObjectV1],
    selected_object_id: Option<&str>,
    page_index: usize,
) -> Vec<&'a PageObjectV1> {
    let mut normal = Vec::new();
    let mut selected = Vec::new();
    for object in objects.iter().filter(|object| object.visible) {
        if page_index > 0 && !matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
            continue;
        }
        if selected_object_id == Some(object.id.as_str()) {
            selected.push(object);
        } else {
            normal.push(object);
        }
    }
    normal.extend(selected);
    normal
}

/// Draws a red origin crosshair on top of the rendered page content.
fn draw_crosshair(context: &gtk::cairo::Context, x: f64, y: f64, zoom: f64) {
    let size = 25.0 / zoom.max(MIN_ZOOM);
    let half = size / 2.0;
    let _ = context.save();
    context.set_source_rgba(0.92, 0.10, 0.12, 0.80);
    context.set_line_width(1.6 / zoom.max(MIN_ZOOM));
    context.move_to(x - half, y);
    context.line_to(x + half, y);
    context.move_to(x, y - half);
    context.line_to(x, y + half);
    let _ = context.stroke();
    let _ = context.restore();
}

/// Returns the selected object's origin point in page coordinates, if one is selected.
fn selected_object_origin_point(
    objects: &[PageObjectV1],
    selected_object_id: Option<&str>,
) -> Option<(f64, f64)> {
    let selected_object_id = selected_object_id?;
    let object = objects.iter().find(|object| object.id == selected_object_id)?;
    Some(frame_origin_point(&object.frame))
}

/// Returns the selected origin point stored in one page frame.
pub(crate) fn frame_origin_point(frame: &PageFrameV1) -> (f64, f64) {
    (length_to_points(frame.x), length_to_points(frame.y))
}

/// Draws a light grid aligned to the page origin and page margins.
fn draw_grid_overlay(
    context: &gtk::cairo::Context,
    page_width: f64,
    page_height: f64,
    setup: &PageSetupV1,
) {
    let step = editor_grid_step_points(setup);
    if step <= 0.0 {
        return;
    }
    let origin_x = length_to_points(setup.margins.left);
    let origin_y = length_to_points(setup.margins.top);
    let line_color = (0.93, 0.94, 0.95, 1.0);
    let _ = context.save();
    context.set_source_rgba(line_color.0, line_color.1, line_color.2, line_color.3);
    context.set_line_width(0.5);

    let mut x = origin_x;
    while x <= page_width {
        context.move_to(x, 0.0);
        context.line_to(x, page_height);
        let _ = context.stroke();
        x += step;
    }
    x = origin_x - step;
    while x >= 0.0 {
        context.move_to(x, 0.0);
        context.line_to(x, page_height);
        let _ = context.stroke();
        x -= step;
    }

    let mut y = origin_y;
    while y <= page_height {
        context.move_to(0.0, y);
        context.line_to(page_width, y);
        let _ = context.stroke();
        y += step;
    }
    y = origin_y - step;
    while y >= 0.0 {
        context.move_to(0.0, y);
        context.line_to(page_width, y);
        let _ = context.stroke();
        y -= step;
    }
    let _ = context.restore();
}

/// Draws thin right-angle guides at the page margins.
fn draw_margin_guides(
    context: &gtk::cairo::Context,
    page_width: f64,
    page_height: f64,
    setup: &PageSetupV1,
) {
    let left = length_to_points(setup.margins.left);
    let top = length_to_points(setup.margins.top);
    let right = (page_width - length_to_points(setup.margins.right)).max(0.0);
    let bottom = (page_height - length_to_points(setup.margins.bottom)).max(0.0);
    let guide = 12.0;
    let _ = context.save();
    context.set_source_rgba(0.35, 0.35, 0.35, 0.9);
    context.set_line_width(0.7);
    for (x, y, horizontal_left, horizontal_right, vertical_top, vertical_bottom) in [
        (left, top, true, false, true, false),
        (right, top, false, true, true, false),
        (left, bottom, true, false, false, true),
        (right, bottom, false, true, false, true),
    ] {
        if horizontal_left {
            context.move_to(x - guide, y);
            context.line_to(x, y);
        }
        if horizontal_right {
            context.move_to(x, y);
            context.line_to(x + guide, y);
        }
        if vertical_top {
            context.move_to(x, y - guide);
            context.line_to(x, y);
        }
        if vertical_bottom {
            context.move_to(x, y);
            context.line_to(x, y + guide);
        }
        let _ = context.stroke();
    }
    let _ = context.restore();
}

/// Returns the active grid spacing in page points for the current paper setup.
pub(crate) fn editor_grid_step_points(setup: &PageSetupV1) -> f64 {
    let step = match setup.unit_system {
        crate::state::PageUnitSystemV1::Metric => LengthV1::millimeters(1.0),
        crate::state::PageUnitSystemV1::UsCustomary => LengthV1::inches(1.0 / 8.0),
    };
    length_to_points(step)
}

/// Returns the vertical and horizontal size of the active resize handles in points.
fn handle_size_points(zoom: f64) -> f64 {
    (8.0 / zoom.max(MIN_ZOOM)).clamp(5.0, 14.0)
}

/// Returns the eight handle centers for one editor rectangle.
fn resize_handle_centers(rect: &RectV1) -> [(f64, f64); 8] {
    let x = length_to_points(rect.x);
    let y = length_to_points(rect.y);
    let width = length_to_points(rect.width);
    let height = length_to_points(rect.height);
    let half_width = width / 2.0;
    let half_height = height / 2.0;
    [
        (x, y),
        (x + half_width, y),
        (x + width, y),
        (x, y + half_height),
        (x + width, y + half_height),
        (x, y + height),
        (x + half_width, y + height),
        (x + width, y + height),
    ]
}
