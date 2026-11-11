use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use crate::image_support::{
    decoded_image_to_cairo_surface, fit_image_to_frame, resolve_image_source,
};
use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1,
    PageSetupV1, QueryResult, RectV1, ReportAttachmentsV1, TextFrameObjectV1, TextRenderContextV1,
    WatermarkObjectV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::color::parse_hex_color;
use crate::ui::workspace::page_layout::common::text_layout::{
    PangoTextLayoutSpec, build_pango_text_layout, pango_text_alignment_offset,
    pango_text_vertical_offset,
};
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};
use pangocairo::functions as pangocairo;

#[cfg(test)]
use crate::state::{
    TextAlignmentV1, TextOverflowModeV1, TextRunV1, TextStyleV1, WatermarkPresetV1,
};
use crate::ui::workspace::page_layout::editor::widgets::query_table::{
    draw_query_table_widget, page_continuation_count,
};
use crate::ui::workspace::page_layout::editor::{EditorBehaviorState, EditorViewportState};

/// Smallest canvas size the editor requests from its parent.
const MIN_EDITOR_CANVAS_WIDTH_PX: i32 = 320;
/// Smallest canvas height the editor requests from its parent.
const MIN_EDITOR_CANVAS_HEIGHT_PX: i32 = 240;
const PAGE_SHADOW_OFFSET_PX: f64 = 8.0;
pub(crate) const CONTINUATION_PAGE_GAP_PX: f64 = 28.0;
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
    selected_cells: Option<&super::column_drag::SelectedCells>,
    report_title: &str,
    page_set_name: &str,
    query_result: Option<&QueryResult>,
    zoom: f64,
    page_index: usize,
    page_count: usize,
    pango_context: &gtk::pango::Context,
) {
    draw_page_objects(
        context,
        objects,
        attachments,
        report_file_path,
        selected_object_id,
        selected_cells,
        report_title,
        page_set_name,
        query_result,
        zoom,
        page_index,
        page_count,
        pango_context,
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

/// Returns the long page number a page number widget previews in the editor, so its fit is visible.
fn sample_page_number(object: &PageObjectV1) -> usize {
    match &object.kind {
        PageObjectKindV1::TextFrame(frame) => frame
            .runs
            .iter()
            .find_map(|run| match run {
                crate::state::TextRunV1::PageNumber { format, .. } => Some(format.sample_number()),
                _ => None,
            })
            .unwrap_or(1),
        _ => 1,
    }
}

/// Returns column letters as wide as the farthest page of a table that spans `page_count` pages.
fn sample_page_letters(page_count: usize) -> String {
    if page_count <= 1 {
        return String::new();
    }
    let width = crate::ui::workspace::page_layout::renderer::render_plan::column_letters(page_count - 1)
        .chars()
        .count();
    "A".repeat(width)
}

/// Draws visible page objects and their editor selection outline.
pub(crate) fn draw_page_objects(
    context: &gtk::cairo::Context,
    objects: &[PageObjectV1],
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    selected_object_id: Option<&str>,
    selected_cells: Option<&super::column_drag::SelectedCells>,
    report_title: &str,
    page_set_name: &str,
    query_result: Option<&QueryResult>,
    zoom: f64,
    page_index: usize,
    page_count: usize,
    pango_context: &gtk::pango::Context,
) {
    let queries = crate::ui::workspace::page_layout::common::layout_adapter::available_queries();
    let database_labels = crate::ui::workspace::page_layout::common::layout_adapter::available_database_labels();
    for object in ordered_page_objects_for_draw(objects, selected_object_id, page_index) {
        let rect = object.top_left_rect();
        // A database name widget shows its connection's name, or a hint while it has none.
        let drawn_object;
        let object = match &object.kind {
            PageObjectKindV1::TextFrame(frame) if frame.is_database_name() => {
                let mut resolved = object.clone();
                resolved.resolve_database_label(&database_labels);
                if let PageObjectKindV1::TextFrame(frame) = &mut resolved.kind {
                    for run in &mut frame.runs {
                        // Only a widget with no query shows the hint. One whose query was deleted
                        // shows nothing, as it does everywhere else.
                        if let crate::state::TextRunV1::DatabaseName { query_id, label } = run
                            && label.is_none()
                            && query_id.trim().is_empty()
                        {
                            *label = Some("Database name".to_string());
                        }
                    }
                }
                drawn_object = resolved;
                &drawn_object
            }
            _ => object,
        };
        if crate::ui::workspace::page_layout::renderer::cairo_draw::draw_simple_object_for_editor(
            context,
            object,
            // The editor previews the widest number and the widest total a page can show.
            crate::ui::workspace::page_layout::renderer::cairo_draw::PageNumbering {
                row: sample_page_number(object),
                total_rows: sample_page_number(object),
                sequence: sample_page_number(object),
                total_sequence: sample_page_number(object),
            },
            // The editor shows the widest label a page can have: one letter per digit of the last column.
            Some(&sample_page_letters(page_count)),
            page_set_name,
            report_title,
        ) {
            // Drawn by the shared renderer, so it matches the preview and PDF.
        } else if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            draw_image_frame(context, &rect, image_frame, attachments, report_file_path);
        }

        let selected = selected_object_id == Some(object.id.as_str());
        // A selected line shows itself in the selection color with a handle on each end, not a box.
        if selected && let PageObjectKindV1::Line(line) = &object.kind {
            draw_line_selection(context, line, zoom);
            continue;
        }
        // Unselected frames are outline-only so the design shows its real colors.
        if selected {
            context.set_source_rgba(0.20, 0.72, 1.0, 0.10);
        } else {
            context.set_source_rgba(0.55, 0.55, 0.55, 0.0);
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
            context.set_source_rgba(0.45, 0.45, 0.45, 0.7);
            context.set_line_width(1.0);
            context.set_dash(&[4.0, 3.0], 0.0);
        }
        let _ = context.stroke();
        context.set_dash(&[], 0.0);
        // Selected cells show their own handles instead of the whole widget's.
        let cells_for_object = selected_cells.filter(|cells| cells.object_id == object.id);
        if selected && cells_for_object.is_none() {
            draw_resize_handles(context, &rect, zoom);
        }
        if let PageObjectKindV1::QueryTable(query_table) = &object.kind {
            // A table may be bound to any report query, not just the page set's own.
            let bound = queries
                .iter()
                .find(|query| Some(query.uuid) == query_table.query_uuid());
            // With no matching query the table has no data; the page set's own result is not a
            // substitute. Only when no queries are known at all does that result stand in.
            let unassigned = bound.is_none() && !queries.is_empty();
            let table_result = match bound {
                Some(query) => query.result.as_deref(),
                None if queries.is_empty() => query_result,
                None => None,
            };
            draw_query_table_widget(
                context,
                object,
                query_table,
                table_result,
                unassigned,
                page_index,
                page_count,
                pango_context,
            );
            if let Some(cells) = cells_for_object {
                super::column_drag::draw_cell_selection(context, object, cells, page_index, zoom);
            }
        }
    }
}

/// Updates the drawing area size so continuation pages remain reachable by scrolling.
pub(crate) fn update_editor_canvas_extent(
    area: &gtk::DrawingArea,
    _page_width: f64,
    _page_height: f64,
    _objects: &[PageObjectV1],
) {
    /*
     * The canvas pans and zooms inside its own viewport, so it must not ask
     * for the full width of every continuation page. Doing that made the
     * window grow wider than the screen and pushed the sidebars off-screen.
     */
    area.set_content_width(MIN_EDITOR_CANVAS_WIDTH_PX);
    area.set_content_height(MIN_EDITOR_CANVAS_HEIGHT_PX);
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
    widget: &gtk::DrawingArea,
) {
    let mut state = state.borrow_mut();
    state.fit_page_if_needed(f64::from(width), f64::from(height));
    state.follow_viewport_resize(f64::from(width), f64::from(height));
    let zoom = state.zoom;
    let pan_x = state.pan_x;
    let pan_y = state.pan_y;
    let page_width = state.page_width;
    let page_height = state.page_height;
    let page_setup = state.page_setup.clone();
    let selected_object_id = state.selected_object_id.clone();
    let selected_cells = state.selected_cells.clone();
    let drag_snap_point = state.drag_snap_point;
    let column_drop = state.column_drop;
    let column_ghost = state.column_ghost.clone();
    let page_set_name = state.page_set_name.clone();
    let selected_origin_point =
        selected_object_origin_point(objects, selected_object_id.as_deref());
    drop(state);

    let pango_context = widget.create_pango_context();
    let continuation_pages = page_continuation_count(objects, page_width);
    let page_stride = page_width + CONTINUATION_PAGE_GAP_PX;
    for page_index in 0..continuation_pages {
        let _ = context.save();
        context.translate(pan_x + page_stride * zoom * page_index as f64, pan_y);
        context.scale(zoom, zoom);
        // The paper goes down first so the grid and margin marks sit on top of it.
        draw_page_shell(context, page_width, page_height);
        if behavior_state.show_grid_overlay {
            draw_grid_overlay(context, page_width, page_height, &page_setup);
        }
        if behavior_state.show_margins {
            draw_margin_guides(context, page_width, page_height, &page_setup);
        }
        draw_page(
            context,
            page_width,
            page_height,
            objects,
            attachments,
            report_file_path,
            selected_object_id.as_deref(),
            selected_cells.as_ref(),
            report_title,
            &page_set_name,
            query_result,
            zoom,
            page_index,
            continuation_pages,
            &pango_context,
        );
        if let Some(ghost) = &column_ghost {
            draw_column_ghost(context, objects, ghost, query_result, page_index, continuation_pages, &pango_context);
        }
        if page_index == 0 {
            if let Some((snap_x, snap_y)) = drag_snap_point {
                draw_crosshair(context, snap_x, snap_y, zoom);
            } else if let Some((origin_x, origin_y)) = selected_origin_point {
                draw_crosshair(context, origin_x, origin_y, zoom);
            }
        }
        if let Some(indicator) = column_drop
            && indicator.page_index == page_index
        {
            context.set_source_rgb(0.10, 0.45, 0.95);
            context.set_line_width(2.5 / zoom);
            context.move_to(indicator.x, indicator.y);
            context.line_to(indicator.x, indicator.y + indicator.height);
            let _ = context.stroke();
        }
        if page_index > 0 {
            context.set_source_rgba(1.0, 1.0, 1.0, 0.26);
            context.rectangle(0.0, 0.0, page_width, page_height);
            let _ = context.fill();
        }
        let _ = context.restore();
    }
}

/// Draws the column being dragged: the place it was picked up from is dimmed, and a
/// half-transparent copy of its header and first rows follows the pointer.
fn draw_column_ghost(
    context: &gtk::cairo::Context,
    objects: &[PageObjectV1],
    ghost: &super::column_drag::ColumnGhost,
    query_result: Option<&QueryResult>,
    page_index: usize,
    page_count: usize,
    pango_context: &gtk::pango::Context,
) {
    let Some(object) = objects.iter().find(|object| object.id == ghost.object_id) else {
        return;
    };
    let Some((_, table_y, table_width, table)) = super::column_drag::table_geometry(object) else {
        return;
    };
    let width = ghost.source_right - ghost.source_left;
    let queries = crate::ui::workspace::page_layout::common::layout_adapter::available_queries();
    let bound = queries.iter().find(|query| Some(query.uuid) == table.query_uuid());
    let unassigned = bound.is_none() && !queries.is_empty();
    let table_result = match bound {
        Some(query) => query.result.as_deref(),
        None if queries.is_empty() => query_result,
        None => None,
    };
    let table_height = length_to_points(object.top_left_rect().height);
    // The copy is as tall as the real column: the header and every row it has on its page.
    let height = super::column_drag::ghost_height(
        table,
        table_height,
        super::column_drag::rows_on_page(table, table_width, table_height, table_result, ghost.source_page),
    );
    if page_index == ghost.source_page {
        context.set_source_rgba(1.0, 1.0, 1.0, 0.55);
        context.rectangle(ghost.source_left, table_y, width, height);
        let _ = context.fill();
    }
    if page_index != ghost.page_index {
        return;
    }
    let _ = context.save();
    context.push_group();
    context.translate(ghost.left - ghost.source_left, 0.0);
    context.rectangle(ghost.source_left, table_y, width, height);
    context.clip();
    draw_query_table_widget(context, object, table, table_result, unassigned, ghost.source_page, page_count, pango_context);
    let _ = context.pop_group_to_source();
    let _ = context.paint_with_alpha(0.6);
    // A thin outline lifts the copy off the page.
    context.set_source_rgba(0.10, 0.45, 0.95, 0.8);
    context.set_line_width(1.0);
    context.rectangle(ghost.left, table_y, width, height);
    let _ = context.stroke();
    let _ = context.restore();
}

/// Draws a selected line in the selection color, with a square drag handle on each end.
fn draw_line_selection(context: &gtk::cairo::Context, line: &crate::state::LineObjectV1, zoom: f64) {
    let (start_x, start_y) = (length_to_points(line.start.x), length_to_points(line.start.y));
    let (end_x, end_y) = (length_to_points(line.end.x), length_to_points(line.end.y));
    let _ = context.save();
    context.set_source_rgb(0.10, 0.65, 1.0);
    // Never thinner than the box outline, so the selected line is easy to see.
    context.set_line_width(length_to_points(line.stroke.width).max(2.2 / zoom.max(MIN_ZOOM)));
    context.move_to(start_x, start_y);
    context.line_to(end_x, end_y);
    let _ = context.stroke();
    let _ = context.restore();
    let handle_size = handle_size_points(zoom);
    let mut handles = vec![(start_x, start_y), (end_x, end_y)];
    // A long enough line also has a handle in the middle that moves all of it.
    handles.extend(super::interaction::line_middle_handle(line, zoom));
    for (x, y) in handles {
        context.set_source_rgb(1.0, 1.0, 1.0);
        context.rectangle(x - handle_size / 2.0, y - handle_size / 2.0, handle_size, handle_size);
        let _ = context.fill_preserve();
        context.set_source_rgb(0.10, 0.65, 1.0);
        context.set_line_width(1.0 / zoom.max(MIN_ZOOM));
        let _ = context.stroke();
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

/// Builds a Pango layout for a text frame.
fn text_frame_layout<'a>(
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
    pango_context: &gtk::pango::Context,
) -> gtk::pango::Layout {
    let text = text_frame.render_plain_text(&TextRenderContextV1 {
page_label: None,
page_set_name: None,
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number: 1,
            total_pages: 1,
        sequence_number: 1,
        total_sequence: 1,
    });

    let spec = PangoTextLayoutSpec {
        text,
        width_points: length_to_points(rect.width),
        font_family: Some(text_frame.style.font_family.clone()),
        font_size_pt: length_to_points(text_frame.style.font_size),
        bold: text_frame.style.bold,
        italic: text_frame.style.italic,
        underline: text_frame.style.underline,
        alignment: text_frame.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    };

    build_pango_text_layout(pango_context, &spec)
}

/// Draws a text frame using its saved font, color, and alignment settings.
fn draw_text_frame(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
    pango_context: &gtk::pango::Context,
) {
    draw_text_frame_background(context, rect, text_frame);
    let layout = text_frame_layout(rect, text_frame, report_title, pango_context);

    let _ = context.save();
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    context.clip();

    let (layout_width, layout_height) = layout.pixel_size();
    let y = length_to_points(rect.y)
        + pango_text_vertical_offset(length_to_points(rect.height), f64::from(layout_height));
    context.move_to(length_to_points(rect.x), y);
    pangocairo::show_layout(context, &layout);

    let x = length_to_points(rect.x)
        + pango_text_alignment_offset(
            length_to_points(rect.width),
            f64::from(layout_width),
            text_frame.style.alignment,
        );
    if text_frame.style.underline {
        let underline_height = (f64::from(layout_height) / 14.0).max(0.75);
        context.set_line_width(underline_height);
        context.move_to(x, y + f64::from(layout_height) + 2.0);
        context.line_to(
            x + f64::from(layout_width),
            y + f64::from(layout_height) + 2.0,
        );
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_text_frame_border(context, rect, text_frame);
}

/// Builds a Pango layout for a current-date widget.
fn current_date_layout(
    rect: &RectV1,
    current_date: &CurrentDateObjectV1,
    pango_context: &gtk::pango::Context,
) -> gtk::pango::Layout {
    let spec = current_date_layout_spec(rect, current_date);
    build_pango_text_layout(pango_context, &spec)
}

/// Builds a Pango layout specification for a current-date widget.
fn current_date_layout_spec(
    rect: &RectV1,
    current_date: &CurrentDateObjectV1,
) -> PangoTextLayoutSpec {
    let text = current_date_text(&current_date.format);

    PangoTextLayoutSpec {
        text,
        width_points: length_to_points(rect.width),
        font_family: Some(current_date.style.font_family.clone()),
        font_size_pt: length_to_points(current_date.style.font_size),
        bold: current_date.style.bold,
        italic: current_date.style.italic,
        underline: current_date.style.underline,
        alignment: current_date.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Draws one current-date object using its saved font and date format.
fn draw_current_date(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    current_date: &CurrentDateObjectV1,
    pango_context: &gtk::pango::Context,
) {
    draw_current_date_background(context, rect, current_date);
    let layout = current_date_layout(rect, current_date, pango_context);

    let _ = context.save();
    context.rectangle(
        length_to_points(rect.x),
        length_to_points(rect.y),
        length_to_points(rect.width),
        length_to_points(rect.height),
    );
    context.clip();

    let (layout_width, layout_height) = layout.pixel_size();
    let y = length_to_points(rect.y)
        + pango_text_vertical_offset(length_to_points(rect.height), f64::from(layout_height));
    context.move_to(length_to_points(rect.x), y);
    pangocairo::show_layout(context, &layout);

    let x = length_to_points(rect.x)
        + pango_text_alignment_offset(
            length_to_points(rect.width),
            f64::from(layout_width),
            current_date.style.alignment,
        );
    if current_date.style.underline {
        let underline_height = (f64::from(layout_height) / 14.0).max(0.75);
        context.set_line_width(underline_height);
        context.move_to(x, y + f64::from(layout_height) + 2.0);
        context.line_to(
            x + f64::from(layout_width),
            y + f64::from(layout_height) + 2.0,
        );
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_current_date_border(context, rect, current_date);
}

/// Builds a Pango layout for a watermark object.
fn watermark_layout(
    rect: &RectV1,
    watermark: &WatermarkObjectV1,
    pango_context: &gtk::pango::Context,
) -> gtk::pango::Layout {
    let spec = watermark_layout_spec(rect, watermark);
    build_pango_text_layout(pango_context, &spec)
}

/// Builds a Pango layout specification for a watermark object.
fn watermark_layout_spec(rect: &RectV1, watermark: &WatermarkObjectV1) -> PangoTextLayoutSpec {
    let text = watermark.resolved_text();

    PangoTextLayoutSpec {
        text,
        width_points: length_to_points(rect.width),
        font_family: Some(watermark.style.font_family.clone()),
        font_size_pt: length_to_points(watermark.style.font_size),
        bold: watermark.style.bold,
        italic: watermark.style.italic,
        underline: watermark.style.underline,
        alignment: watermark.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Draws one watermark object as a large faint diagonal overlay.
fn draw_watermark(
    context: &gtk::cairo::Context,
    rect: &RectV1,
    watermark: &WatermarkObjectV1,
    pango_context: &gtk::pango::Context,
) {
    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }

    let layout = watermark_layout(rect, watermark, pango_context);
    let (layout_width, layout_height) = layout.pixel_size();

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
    let opacity = f64::from(watermark.opacity_percent.min(100)) / 100.0;
    let (red, green, blue, alpha) =
        parse_hex_color(&watermark.style.color).unwrap_or((0.12, 0.13, 0.14, 1.0));
    context.set_source_rgba(red, green, blue, alpha * opacity);
    let font_size = length_to_points(watermark.style.font_size);
    let (step_x, step_y) = watermark_repeat_step(f64::from(layout_width), font_size);
    for tile in watermark_tile_positions(
        length_to_points(rect.width),
        length_to_points(rect.height),
        watermark.repeat,
        step_x,
        step_y,
        font_size,
    ) {
        context.move_to(
            tile.x - (f64::from(layout_width) / 2.0),
            tile.y + (f64::from(layout_height) / 2.0),
        );
        pangocairo::show_layout(context, &layout);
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

    if image_frame.source.is_unset() {
        return;
    }
    let Ok(cached) = crate::image_support::cached_image(&image_frame.source, attachments, report_file_path)
    else {
        // The reference cannot be loaded; show a stand-in until a broken-link icon exists.
        context.set_source_rgb(0.35, 0.35, 0.35);
        context.set_font_size(10.0);
        context.move_to(length_to_points(rect.x) + 4.0, length_to_points(rect.y) + 14.0);
        let _ = context.show_text("broken link");
        return;
    };
    let surface = &cached.surface;
    let placement = fit_image_to_frame(
        image_frame.fit_mode,
        length_to_points(rect.width),
        length_to_points(rect.height),
        cached.width,
        cached.height,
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
        placement.width / f64::from(surface.width().max(1)),
        placement.height / f64::from(surface.height().max(1)),
    );
    let _ = context.set_source_surface(surface, 0.0, 0.0);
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
    let object = objects
        .iter()
        .find(|object| object.id == selected_object_id)?;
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
    let line_color = (0.30, 0.50, 0.85, 0.22);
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

/// Builds a Pango layout specification for a text frame.
#[cfg(test)]
fn text_frame_layout_spec(
    rect: &RectV1,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
) -> PangoTextLayoutSpec {
    let text = text_frame.render_plain_text(&TextRenderContextV1 {
page_label: None,
page_set_name: None,
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        sequence_number: 0,
            total_sequence: 0,
            total_pages: 0,
            page_number: 1,
    });

    PangoTextLayoutSpec {
        text,
        width_points: length_to_points(rect.width),
        font_family: Some(text_frame.style.font_family.clone()),
        font_size_pt: length_to_points(text_frame.style.font_size),
        bold: text_frame.style.bold,
        italic: text_frame.style.italic,
        underline: text_frame.style.underline,
        alignment: text_frame.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Confirms the helper uses the frame width, not the text length, as the layout width.
    #[test]
    fn text_frame_layout_spec_uses_the_frame_width_for_measurement() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let text_frame = TextFrameObjectV1 {
            runs: vec![TextRunV1::Literal {
                value: "Short".to_string(),
            }],
            style: TextStyleV1 {
                font_family: "Sans".to_string(),
                font_size: LengthV1::millimeters(3.0),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::Clip,
        };

        let spec = text_frame_layout_spec(&rect, &text_frame, "Report");

        assert_eq!(
            spec.width_points,
            length_to_points(LengthV1::millimeters(50.0)),
            "Layout width should use frame width."
        );
    }

    /// Confirms the helper preserves alignment and style flags.
    #[test]
    fn text_frame_layout_spec_preserves_alignment_and_style_flags() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let text_frame = TextFrameObjectV1 {
            runs: vec![TextRunV1::Literal {
                value: "Test".to_string(),
            }],
            style: TextStyleV1 {
                font_family: "Serif".to_string(),
                font_size: LengthV1::millimeters(3.0),
                bold: true,
                italic: true,
                underline: true,
                alignment: TextAlignmentV1::Right,
                color: "#ff0000".to_string(),
            },
            background_color: Some("#ffffff".to_string()),
            border: None,
            overflow: TextOverflowModeV1::Clip,
        };

        let spec = text_frame_layout_spec(&rect, &text_frame, "Report");

        assert_eq!(
            spec.font_family,
            Some("Serif".to_string()),
            "Font family should be preserved."
        );
        assert!(spec.bold, "Bold should be preserved.");
        assert!(spec.italic, "Italic should be preserved.");
        assert!(spec.underline, "Underline should be preserved.");
        assert_eq!(
            spec.alignment,
            TextAlignmentV1::Right,
            "Alignment should be preserved."
        );
    }

    /// Confirms the helper uses the frame width, not the rendered string length, as the layout width.
    #[test]
    fn current_date_layout_spec_uses_the_frame_width_for_measurement() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let current_date = CurrentDateObjectV1 {
            format: None,
            style: TextStyleV1 {
                font_family: "Sans".to_string(),
                font_size: LengthV1::millimeters(3.0),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::Clip,
        };

        let spec = current_date_layout_spec(&rect, &current_date);

        assert_eq!(
            spec.width_points,
            length_to_points(LengthV1::millimeters(50.0)),
            "Layout width should use frame width."
        );
    }

    /// Confirms the helper preserves alignment and style flags.
    #[test]
    fn current_date_layout_spec_preserves_alignment_and_style_flags() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let current_date = CurrentDateObjectV1 {
            format: None,
            style: TextStyleV1 {
                font_family: "Serif".to_string(),
                font_size: LengthV1::millimeters(3.0),
                bold: true,
                italic: true,
                underline: true,
                alignment: TextAlignmentV1::Right,
                color: "#ff0000".to_string(),
            },
            background_color: Some("#ffffff".to_string()),
            border: None,
            overflow: TextOverflowModeV1::Clip,
        };

        let spec = current_date_layout_spec(&rect, &current_date);

        assert_eq!(
            spec.font_family,
            Some("Serif".to_string()),
            "Font family should be preserved."
        );
        assert!(spec.bold, "Bold should be preserved.");
        assert!(spec.italic, "Italic should be preserved.");
        assert!(spec.underline, "Underline should be preserved.");
        assert_eq!(
            spec.alignment,
            TextAlignmentV1::Right,
            "Alignment should be preserved."
        );
    }

    /// Confirms the helper preserves the selected font size.
    #[test]
    fn watermark_layout_spec_uses_the_saved_font_size() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Confidential,
            text: None,
            style: TextStyleV1 {
                font_family: "Serif".to_string(),
                font_size: LengthV1::millimeters(4.0),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            opacity_percent: 50,
            repeat: false,
        };

        let spec = watermark_layout_spec(&rect, &watermark);

        assert_eq!(
            spec.font_size_pt,
            length_to_points(LengthV1::millimeters(4.0)),
            "Font size should be preserved."
        );
    }

    /// Confirms the helper preserves alignment and style flags.
    #[test]
    fn watermark_layout_spec_preserves_alignment_and_style_flags() {
        let rect = RectV1 {
            x: LengthV1::millimeters(10.0),
            y: LengthV1::millimeters(10.0),
            width: LengthV1::millimeters(50.0),
            height: LengthV1::millimeters(20.0),
        };
        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Confidential,
            text: None,
            style: TextStyleV1 {
                font_family: "Serif".to_string(),
                font_size: LengthV1::millimeters(3.0),
                bold: true,
                italic: true,
                underline: true,
                alignment: TextAlignmentV1::Right,
                color: "#ff0000".to_string(),
            },
            opacity_percent: 50,
            repeat: false,
        };

        let spec = watermark_layout_spec(&rect, &watermark);

        assert_eq!(
            spec.font_family,
            Some("Serif".to_string()),
            "Font family should be preserved."
        );
        assert!(spec.bold, "Bold should be preserved.");
        assert!(spec.italic, "Italic should be preserved.");
        assert!(spec.underline, "Underline should be preserved.");
        assert_eq!(
            spec.alignment,
            TextAlignmentV1::Right,
            "Alignment should be preserved."
        );
    }
}
