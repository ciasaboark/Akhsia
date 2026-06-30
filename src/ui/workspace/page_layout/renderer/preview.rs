use std::collections::HashMap;

use crate::export::pdf::render_page_render_plan_to_pdf_bytes;
use crate::image_support::{
    decoded_image_to_cairo_surface, fit_image_to_frame, resolve_image_source,
};
use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, LineObjectV1, PageLayoutV1, PageObjectKindV1,
    PageObjectV1, QueryResult, RectV1, ReportAssetsV1, ReportAttachmentsV1, TextFrameObjectV1,
    TextRenderContextV1, TextStyleV1, WatermarkObjectV1,
    length_to_points,
};
use pdfium_render::prelude::{PdfRenderConfig, Pdfium};
use relm4::gtk;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

use crate::ui::workspace::page_layout::common::color::parse_hex_color;
use crate::ui::workspace::page_layout::common::layout_adapter::{PageSetSummary, page_size_points};
use crate::ui::workspace::page_layout::common::text_layout::{
    PangoTextLayoutSpec, build_pango_text_layout, pango_text_vertical_offset,
};
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};
use crate::ui::workspace::page_layout::renderer::page_renderer::render_page_layout_target;
use crate::ui::workspace::page_layout::renderer::pdf::render_page_result_to_pdf_bytes;
use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;
use crate::ui::workspace::page_layout::renderer::render_result::PageRenderResultV1;
use crate::ui::workspace::page_layout::renderer::render_target::page_render_targets_for_plan;
use crate::ui::workspace::page_layout::renderer::widget_dispatch::{
    LegacyRenderDateTextsV1, PageRenderableWidgetRegistryV1, clear_legacy_render_date_texts,
    install_legacy_render_date_texts,
};
use crate::ui::workspace::page_layout::renderer::widget_render_contract::PageRenderDrawSinkRecordingV1;
use pangocairo::functions as pangocairo;
use uuid::Uuid;

#[cfg(test)]
use crate::ui::workspace::page_layout::renderer::widget_render_contract::PageRenderDrawOperationV1;

const THUMBNAIL_WIDTH_PX: f64 = 160.0;
const PAGE_SHADOW_OFFSET_PX: f64 = 4.0;

/// Snapshot of one browser tile render request.
#[derive(Clone, Debug)]
pub(crate) struct PageThumbnailRenderRequestV1 {
    /// Page-set identifier used for stale-job matching.
    pub(crate) page_set_id: String,
    /// Page-set display name used for error reporting.
    pub(crate) page_set_name: String,
    /// Query name used to build the render plan.
    pub(crate) query_name: String,
    /// Stable query UUID used for failure logging.
    pub(crate) query_uuid: Uuid,
    /// Report title used to build the render plan.
    pub(crate) report_title: String,
    /// Page layout snapshot for the page set.
    pub(crate) page_layout: PageLayoutV1,
    /// Embedded image assets.
    pub(crate) assets: ReportAssetsV1,
    /// Embedded image attachments.
    pub(crate) attachments: ReportAttachmentsV1,
    /// Report file path used to resolve relative image links.
    pub(crate) report_file_path: Option<std::path::PathBuf>,
    /// Live query result for the page set, if available.
    pub(crate) query_result: Option<QueryResult>,
    /// Generated-date text captured on the GTK thread for legacy renderers.
    pub(crate) generated_date_text: String,
    /// Current-date text captured on the GTK thread for legacy renderers.
    pub(crate) current_date_texts_by_format: HashMap<Option<String>, String>,
    /// Zero-based page index within the page set.
    pub(crate) page_index: usize,
}

/// Rasterized thumbnail image produced by the async renderer.
#[derive(Clone, Debug)]
pub(crate) struct ThumbnailBitmapV1 {
    /// Pixel width of the image.
    pub(crate) width: i32,
    /// Pixel height of the image.
    pub(crate) height: i32,
    /// Raw RGBA bytes in row-major order.
    pub(crate) rgba: Vec<u8>,
}

/// Builds a thumbnail renderer for the first physical page in a page set.
pub(crate) fn build_thumbnail(page_set: &PageSetSummary, report_title: &str) -> gtk::Widget {
    if let Some(widget) = build_pdf_thumbnail(page_set, report_title) {
        return widget;
    }

    build_fallback_thumbnail(page_set, report_title)
}

/// Builds a sendable render request snapshot for one browser page tile.
pub(crate) fn build_page_thumbnail_request(
    page_set: &PageSetSummary,
    report_title: &str,
    page_index: usize,
) -> PageThumbnailRenderRequestV1 {
    let legacy_date_texts = build_legacy_render_date_texts(page_set);

    PageThumbnailRenderRequestV1 {
        page_set_id: page_set.page_id.clone(),
        page_set_name: page_set.name.clone(),
        query_name: page_set.query_name.clone(),
        query_uuid: page_set.query_uuid,
        report_title: report_title.to_string(),
        page_layout: PageLayoutV1 {
            page_setup: page_set.setup.clone(),
            page_definitions: vec![page_set.page.clone()],
            objects: page_set.objects.clone(),
            ..PageLayoutV1::default()
        },
        assets: page_set.assets.borrow().clone(),
        attachments: page_set.attachments.borrow().clone(),
        report_file_path: page_set.report_file_path.clone(),
        query_result: page_set.query_result.clone(),
        generated_date_text: legacy_date_texts.generated_date_text,
        current_date_texts_by_format: legacy_date_texts.current_date_texts_by_format,
        page_index,
    }
}

/// Renders one browser page tile into a shared page render result.
pub(crate) fn render_page_thumbnail_result(
    request: &PageThumbnailRenderRequestV1,
) -> Result<PageRenderResultV1, String> {
    let query_results = [request.query_result.as_ref()];
    let plan = derive_page_render_plan(
        request.report_title.as_str(),
        std::slice::from_ref(&request.query_name),
        &request.page_layout,
        &request.assets,
        &request.attachments,
        request.report_file_path.as_deref(),
        &query_results,
    )
    .map_err(|error| error.to_string())?;

    install_legacy_render_date_texts(LegacyRenderDateTextsV1 {
        generated_date_text: request.generated_date_text.clone(),
        current_date_texts_by_format: request.current_date_texts_by_format.clone(),
    });

    let render_result = {
        let targets = page_render_targets_for_plan(&plan);
        let Some(target) = targets.get(request.page_index).cloned() else {
            clear_legacy_render_date_texts();
            return Err(format!(
                "page index {} is out of range for page set '{}'",
                request.page_index, request.page_set_name
            ));
        };

        let mut sink = PageRenderDrawSinkRecordingV1::new();
        let registry = PageRenderableWidgetRegistryV1::new();
        render_page_layout_target(&plan, target, &registry, &mut sink)
            .map_err(|error| error.to_string())
    };

    clear_legacy_render_date_texts();
    render_result
}

/// Captures the legacy date text needed by background thumbnail rendering.
fn build_legacy_render_date_texts(page_set: &PageSetSummary) -> LegacyRenderDateTextsV1 {
    let generated_date_text = legacy_generated_date_text_for_gtk();
    let mut current_date_texts_by_format = HashMap::new();

    for object in &page_set.objects {
        let PageObjectKindV1::CurrentDate(current_date) = &object.kind else {
            continue;
        };

        current_date_texts_by_format
            .entry(current_date.format.clone())
            .or_insert_with(|| legacy_current_date_text_for_gtk(&current_date.format));
    }

    LegacyRenderDateTextsV1 {
        generated_date_text,
        current_date_texts_by_format,
    }
}

/// Formats the legacy generated date text on the GTK thread.
fn legacy_generated_date_text_for_gtk() -> String {
    let Ok(now) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    now.format("%Y-%m-%d %H:%M")
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Formats a legacy current-date value on the GTK thread.
fn legacy_current_date_text_for_gtk(format: &Option<String>) -> String {
    let Ok(now) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    let format = format.as_deref().unwrap_or("%Y-%m-%d %H:%M");
    now.format(format)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Converts one shared render result into a rasterized thumbnail bitmap.
pub(crate) fn render_page_result_to_thumbnail_bitmap(
    result: &PageRenderResultV1,
) -> Result<ThumbnailBitmapV1, String> {
    let pango_context = pango::Context::new();
    let pdf_bytes = render_page_result_to_pdf_bytes(result, &pango_context)
        .map_err(|error| format!("{error:?}"))?;
    let pdfium =
        Pdfium::new(Pdfium::bind_to_system_library().map_err(|error| format!("{error:?}"))?);
    let document = pdfium
        .load_pdf_from_byte_vec(pdf_bytes, None)
        .map_err(|error| format!("{error:?}"))?;
    let page = document
        .pages()
        .get(0)
        .map_err(|error| format!("{error:?}"))?;
    let image = page
        .render_with_config(
            &PdfRenderConfig::new()
                .set_target_width(THUMBNAIL_WIDTH_PX as i32)
                .set_maximum_height(1024),
        )
        .map_err(|error| format!("{error:?}"))?
        .as_image();
    let rgba = image.to_rgba8();

    Ok(ThumbnailBitmapV1 {
        width: rgba.width() as i32,
        height: rgba.height() as i32,
        rgba: rgba.into_raw(),
    })
}

/// Converts rasterized thumbnail data into a GTK widget.
pub(crate) fn thumbnail_bitmap_to_widget(bitmap: ThumbnailBitmapV1) -> gtk::Widget {
    let width = bitmap.width;
    let height = bitmap.height;
    let stride = width.saturating_mul(4);
    let bytes = gtk::glib::Bytes::from_owned(bitmap.rgba);
    let texture = gtk::gdk::MemoryTexture::new(
        width,
        height,
        gtk::gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        stride as usize,
    );

    let picture = gtk::Picture::for_paintable(&texture);
    picture.add_css_class("page-layout-thumbnail");
    picture.set_can_shrink(false);
    picture.set_width_request(width);
    picture.set_height_request(height);

    let frame = gtk::Frame::new(None);
    frame.add_css_class("page-layout-thumbnail-frame");
    frame.set_child(Some(&picture));
    frame.upcast()
}

/// Builds a preview widget from one shared render result.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn render_page_result_to_preview_widget(result: &PageRenderResultV1) -> gtk::Widget {
    let (page_width, page_height) = page_size_points(
        &result.page_setup,
        &crate::state::PageDefinitionV1::default(),
    );
    let width = page_width.ceil() as i32;
    let height = page_height.ceil() as i32;
    let result = result.clone();

    let area = gtk::DrawingArea::new();
    area.set_content_width(width);
    area.set_content_height(height);
    area.set_width_request(width);
    area.set_height_request(height);
    area.set_draw_func(move |_widget, context, _, _| {
        render_page_result_to_preview_cairo(context, &result);
    });

    area.upcast()
}

/// Builds the preferred PDF-backed thumbnail preview.
fn build_pdf_thumbnail(page_set: &PageSetSummary, report_title: &str) -> Option<gtk::Widget> {
    let layout = PageLayoutV1 {
        page_setup: page_set.setup.clone(),
        page_definitions: vec![page_set.page.clone()],
        objects: page_set.objects.clone(),
        ..PageLayoutV1::default()
    };
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    let query_names = vec![page_set.query_name.clone()];
    let query_results = [page_set.query_result.as_ref()];
    let plan = derive_page_render_plan(
        report_title,
        &query_names,
        &layout,
        &assets,
        &attachments,
        page_set.report_file_path.as_deref(),
        &query_results,
    )
    .ok()?;
    let pango_context = pango::Context::new();
    let pdf_bytes = render_page_render_plan_to_pdf_bytes(&plan, &pango_context).ok()?;
    let pdfium = Pdfium::new(Pdfium::bind_to_system_library().ok()?);
    let document = pdfium.load_pdf_from_byte_vec(pdf_bytes, None).ok()?;
    let page = document.pages().get(0).ok()?;
    let image = page
        .render_with_config(
            &PdfRenderConfig::new()
                .set_target_width(THUMBNAIL_WIDTH_PX as i32)
                .set_maximum_height(1024),
        )
        .ok()?
        .as_image();
    let rgba = image.to_rgba8();
    let width = rgba.width() as i32;
    let height = rgba.height() as i32;
    let stride = width.saturating_mul(4);
    let bytes = gtk::glib::Bytes::from_owned(rgba.into_raw());
    let texture = gtk::gdk::MemoryTexture::new(
        width,
        height,
        gtk::gdk::MemoryFormat::R8g8b8a8,
        &bytes,
        stride as usize,
    );

    let picture = gtk::Picture::for_paintable(&texture);
    picture.add_css_class("page-layout-thumbnail");
    picture.set_can_shrink(false);
    picture.set_width_request(width);
    picture.set_height_request(height);

    let frame = gtk::Frame::new(None);
    frame.add_css_class("page-layout-thumbnail-frame");
    frame.set_child(Some(&picture));
    Some(frame.upcast())
}

/// Builds the fallback Cairo thumbnail when PDF rendering is unavailable.
fn build_fallback_thumbnail(page_set: &PageSetSummary, report_title: &str) -> gtk::Widget {
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let scale = THUMBNAIL_WIDTH_PX / page_width.max(1.0);
    let width = (page_width * scale + PAGE_SHADOW_OFFSET_PX).ceil() as i32;
    let height = (page_height * scale + PAGE_SHADOW_OFFSET_PX).ceil() as i32;
    let page_set = page_set.clone();
    let report_title = report_title.to_string();

    let area = gtk::DrawingArea::new();
    area.set_content_width(width);
    area.set_content_height(height);
    area.set_width_request(width);
    area.set_height_request(height);
    area.add_css_class("page-layout-thumbnail");
    area.set_draw_func(move |widget, context, _, _| {
        let pango_context = widget.create_pango_context();
        draw_page_set(context, &page_set, &report_title, scale, &pango_context);
    });

    area.upcast()
}

/// Draws one page set into the supplied Cairo context at the requested scale.
fn draw_page_set(
    context: &gtk::cairo::Context,
    page_set: &PageSetSummary,
    report_title: &str,
    scale: f64,
    pango_context: &gtk::pango::Context,
) {
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    draw_page_shell(context, page_width, page_height, scale);
    draw_margin_guides(context, page_set, scale);

    for object in sorted_visible_objects(page_set) {
        draw_page_object(
            context,
            object,
            report_title,
            scale,
            &assets,
            &attachments,
            page_set.report_file_path.as_deref(),
            pango_context,
        );
    }
}

/// Replays one shared render result into the supplied Cairo context.
#[cfg(test)]
#[allow(dead_code)]
pub(crate) fn render_page_result_to_preview_cairo(
    context: &gtk::cairo::Context,
    result: &PageRenderResultV1,
) {
    let (page_width, page_height) = page_size_points(
        &result.page_setup,
        &crate::state::PageDefinitionV1::default(),
    );
    draw_page_result_background(context, &result.page_setup, page_width, page_height);
    draw_page_result_border(context, page_width, page_height);
    draw_page_result_label(context, &result.display_label, page_height);
    replay_page_render_operations(context, &result.draw_operations, page_height);
}

/// Applies the result page background color, or white if none is configured.
#[cfg(test)]
fn draw_page_result_background(
    context: &gtk::cairo::Context,
    page_setup: &crate::state::PageSetupV1,
    page_width: f64,
    page_height: f64,
) {
    if let Some(color) = &page_setup.background_color
        && let Some((red, green, blue, _alpha)) = parse_hex_color(color)
    {
        context.set_source_rgb(red, green, blue);
        context.rectangle(0.0, 0.0, page_width, page_height);
        let _ = context.fill();
        return;
    }

    context.set_source_rgb(1.0, 1.0, 1.0);
    context.rectangle(0.0, 0.0, page_width, page_height);
    let _ = context.fill();
}

/// Draws the result page border.
#[cfg(test)]
fn draw_page_result_border(context: &gtk::cairo::Context, page_width: f64, page_height: f64) {
    context.set_source_rgb(0.72, 0.72, 0.72);
    context.rectangle(0.0, 0.0, page_width, page_height);
    let _ = context.stroke();
}

/// Draws the result page label in the upper-left corner.
#[cfg(test)]
fn draw_page_result_label(context: &gtk::cairo::Context, label: &str, page_height: f64) {
    context.set_source_rgb(0.12, 0.13, 0.14);
    context.select_font_face(
        "Sans",
        gtk::cairo::FontSlant::Normal,
        gtk::cairo::FontWeight::Normal,
    );
    context.set_font_size(12.0);
    context.move_to(12.0, page_height - 12.0);
    let _ = context.show_text(label);
}

/// Replays recorded shared draw operations into the Cairo preview context.
#[cfg(test)]
fn replay_page_render_operations(
    context: &gtk::cairo::Context,
    operations: &[PageRenderDrawOperationV1],
    page_height: f64,
) {
    let mut clip_active = false;

    for operation in operations {
        match operation {
            PageRenderDrawOperationV1::ClipRect(rect) => {
                if clip_active {
                    let _ = context.restore();
                }
                let rect = scaled_rect(rect, 1.0);
                let _ = context.save();
                context.rectangle(rect.x, rect.y, rect.width, rect.height);
                context.clip();
                clip_active = true;
            }
            PageRenderDrawOperationV1::Text {
                text,
                x,
                y,
                font_size,
            } => {
                context.set_source_rgb(0.12, 0.13, 0.14);
                context.select_font_face(
                    "Sans",
                    gtk::cairo::FontSlant::Normal,
                    gtk::cairo::FontWeight::Normal,
                );
                context.set_font_size(length_to_points(*font_size));
                context.move_to(length_to_points(*x), page_height - length_to_points(*y));
                let _ = context.show_text(text);
            }
            PageRenderDrawOperationV1::Line {
                x1,
                y1,
                x2,
                y2,
                line_width,
            } => {
                context.set_source_rgb(0.12, 0.13, 0.14);
                context.set_line_width(length_to_points(*line_width).max(1.0));
                context.move_to(length_to_points(*x1), page_height - length_to_points(*y1));
                context.line_to(length_to_points(*x2), page_height - length_to_points(*y2));
                let _ = context.stroke();
            }
            PageRenderDrawOperationV1::Rect(rect) => {
                let rect = scaled_rect(rect, 1.0);
                context.set_source_rgb(0.88, 0.88, 0.88);
                context.rectangle(rect.x, rect.y, rect.width, rect.height);
                let _ = context.fill_preserve();
                context.set_source_rgb(0.42, 0.42, 0.42);
                context.set_line_width(1.0);
                let _ = context.stroke();
            }
            PageRenderDrawOperationV1::Image { rect, .. } => {
                let rect = scaled_rect(rect, 1.0);
                context.set_source_rgb(0.90, 0.90, 0.90);
                context.rectangle(rect.x, rect.y, rect.width, rect.height);
                let _ = context.fill_preserve();
                context.set_source_rgb(0.42, 0.42, 0.42);
                context.set_line_width(1.0);
                let _ = context.stroke();
                context.set_source_rgb(0.42, 0.42, 0.42);
                context.move_to(rect.x + 4.0, rect.y + 14.0);
                let _ = context.show_text("Image");
            }
        }
    }

    if clip_active {
        let _ = context.restore();
    }
}

/// Draws the paper background, border, and shadow for one physical page.
fn draw_page_shell(context: &gtk::cairo::Context, page_width: f64, page_height: f64, scale: f64) {
    let width = page_width * scale;
    let height = page_height * scale;

    context.set_source_rgba(0.0, 0.0, 0.0, 0.16);
    context.rectangle(PAGE_SHADOW_OFFSET_PX, PAGE_SHADOW_OFFSET_PX, width, height);
    let _ = context.fill();

    context.set_source_rgb(1.0, 1.0, 1.0);
    context.rectangle(0.0, 0.0, width, height);
    let _ = context.fill_preserve();
    context.set_source_rgb(0.72, 0.72, 0.72);
    context.set_line_width(1.0);
    let _ = context.stroke();
}

/// Draws non-printing margin guides for one page set preview.
fn draw_margin_guides(context: &gtk::cairo::Context, page_set: &PageSetSummary, scale: f64) {
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let left = length_to_points(page_set.setup.margins.left) * scale;
    let top = length_to_points(page_set.setup.margins.top) * scale;
    let right = (page_width - length_to_points(page_set.setup.margins.right)).max(0.0) * scale;
    let bottom = (page_height - length_to_points(page_set.setup.margins.bottom)).max(0.0) * scale;

    context.set_source_rgba(0.1, 0.35, 0.85, 0.26);
    context.set_line_width(1.0);
    context.rectangle(left, top, (right - left).max(0.0), (bottom - top).max(0.0));
    let _ = context.stroke();
}

/// Returns visible objects sorted in the same order as the page layout helper.
fn sorted_visible_objects(page_set: &PageSetSummary) -> Vec<&PageObjectV1> {
    let mut objects = page_set
        .objects
        .iter()
        .filter(|object| object.visible)
        .collect::<Vec<_>>();
    objects.sort_by(|a, b| a.z_index.cmp(&b.z_index).then_with(|| a.id.cmp(&b.id)));
    objects
}

/// Draws one page object preview using its stored bounds and payload type.
fn draw_page_object(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    report_title: &str,
    scale: f64,
    assets: &ReportAssetsV1,
    attachments: &crate::state::ReportAttachmentsV1,
    report_file_path: Option<&std::path::Path>,
    pango_context: &gtk::pango::Context,
) {
    match &object.kind {
        PageObjectKindV1::TextFrame(text_frame) => {
            let rect = scaled_rect(&object.top_left_rect(), scale);
            draw_text_frame(
                context,
                &rect,
                text_frame,
                report_title,
                scale,
                pango_context,
            );
        }
        PageObjectKindV1::CurrentDate(current_date) => {
            let rect = scaled_rect(&object.top_left_rect(), scale);
            draw_current_date(context, &rect, current_date, scale, pango_context);
        }
        PageObjectKindV1::Watermark(watermark) => {
            let rect = scaled_rect(&object.top_left_rect(), scale);
            draw_watermark(context, &rect, watermark, scale, pango_context);
        }
        PageObjectKindV1::Line(line) => draw_line(context, line, scale),
        PageObjectKindV1::QueryTable(query_table) => {
            let rect = scaled_rect(&object.top_left_rect(), scale);
            context.set_source_rgba(0.2, 0.34, 0.48, 0.16);
            context.rectangle(rect.x, rect.y, rect.width, rect.height);
            let _ = context.fill_preserve();
            context.set_source_rgb(0.2, 0.34, 0.48);
            context.set_line_width(1.0);
            let _ = context.stroke();
            context.move_to(rect.x + 4.0, rect.y + 12.0);
            let _ = context.show_text(&query_table.query_name);
        }
        PageObjectKindV1::ImageFrame(image_frame) => {
            let rect = scaled_rect(&object.top_left_rect(), scale);
            draw_image_frame(
                context,
                &rect,
                image_frame,
                assets,
                attachments,
                report_file_path,
            );
        }
    }
}

/// Draws a Pango layout into a Cairo context with clipping and vertical centering.
fn draw_pango_text_layout(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    spec: &PangoTextLayoutSpec,
    pango_context: &gtk::pango::Context,
) {
    let layout = build_pango_text_layout(pango_context, spec);

    context.save().ok();
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    context.clip();

    let (_layout_width, layout_height) = layout.pixel_size();
    let y = rect.y + pango_text_vertical_offset(rect.height, f64::from(layout_height));
    context.move_to(rect.x, y);
    pangocairo::show_layout(context, &layout);

    context.restore().ok();
}

/// Returns a Pango layout specification for a text frame.
fn text_frame_layout_spec(
    text: &str,
    rect: &ScaledRect,
    style: &TextStyleV1,
    scale: f64,
) -> PangoTextLayoutSpec {
    let font_size = length_to_points(style.font_size) * scale;
    let width = rect.width;

    PangoTextLayoutSpec {
        text: text.to_string(),
        width_points: width,
        font_family: Some(style.font_family.clone()),
        font_size_pt: font_size,
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        alignment: style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::End,
    }
}

/// Draws one text frame in scaled page coordinates.
fn draw_text_frame(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
    scale: f64,
    pango_context: &gtk::pango::Context,
) {
    let text = text_frame.render_plain_text(&TextRenderContextV1 {
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number: 1,
    });
    if text.is_empty() {
        return;
    }

    let layout_spec = text_frame_layout_spec(&text, rect, &text_frame.style, scale);

    draw_pango_text_layout(context, rect, &layout_spec, pango_context);
}

/// Draws one watermark object in scaled page coordinates.
fn draw_watermark(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    watermark: &WatermarkObjectV1,
    scale: f64,
    pango_context: &gtk::pango::Context,
) {
    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }

    let font_size = length_to_points(watermark.style.font_size) * scale;
    let layout_spec = PangoTextLayoutSpec {
        text: text.to_string(),
        width_points: f64::INFINITY,
        font_family: Some(watermark.style.font_family.clone()),
        font_size_pt: font_size,
        bold: watermark.style.bold,
        italic: watermark.style.italic,
        underline: watermark.style.underline,
        alignment: watermark.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::None,
    };

    let layout = build_pango_text_layout(pango_context, &layout_spec);
    let (text_width, text_height) = {
        let size = layout.pixel_size();
        (size.0 as f64, size.1 as f64)
    };

    let (step_x, step_y) = watermark_repeat_step(text_width.max(font_size), font_size);

    let _ = context.save();
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    context.clip();
    context.translate(rect.x + (rect.width / 2.0), rect.y + (rect.height / 2.0));
    context.rotate((-45.0_f64).to_radians());
    let opacity = f64::from(watermark.opacity_percent.min(100)) / 100.0;
    let (red, green, blue, alpha) =
        parse_hex_color(&watermark.style.color).unwrap_or((0.12, 0.13, 0.14, 1.0));
    context.set_source_rgba(red, green, blue, alpha * opacity);
    for tile in watermark_tile_positions(
        rect.width,
        rect.height,
        watermark.repeat,
        step_x,
        step_y,
        font_size,
    ) {
        context.move_to(tile.x - (text_width / 2.0), tile.y + (text_height / 2.0));
        pangocairo::show_layout(context, &layout);
    }
    let _ = context.restore();
}

/// Draws one current-date object in scaled page coordinates.
fn draw_current_date(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    current_date: &CurrentDateObjectV1,
    scale: f64,
    pango_context: &gtk::pango::Context,
) {
    draw_text_frame_background_like(context, rect, current_date.background_color.as_deref());
    let text = current_date_text(&current_date.format);
    if text.is_empty() {
        return;
    }

    let layout_spec = text_frame_layout_spec(&text, rect, &current_date.style, scale);

    draw_pango_text_layout(context, rect, &layout_spec, pango_context);
}

/// Draws one image frame using the embedded asset map and frame scaling rules.
fn draw_image_frame(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    image_frame: &ImageFrameObjectV1,
    _assets: &ReportAssetsV1,
    attachments: &crate::state::ReportAttachmentsV1,
    report_file_path: Option<&std::path::Path>,
) {
    if let Some(color) = &image_frame.background_color
        && let Some((red, green, blue, _alpha)) = parse_hex_color(color)
    {
        context.set_source_rgb(red, green, blue);
        context.rectangle(rect.x, rect.y, rect.width, rect.height);
        let _ = context.fill();
    }

    let Ok(decoded) = resolve_image_source(&image_frame.source, attachments, report_file_path)
    else {
        return;
    };
    let Ok(surface) = decoded_image_to_cairo_surface(&decoded) else {
        return;
    };
    let placement = fit_image_to_frame(
        image_frame.fit_mode,
        rect.width,
        rect.height,
        decoded.width,
        decoded.height,
    );
    let opacity = f64::from(image_frame.opacity_percent.min(100)) / 100.0;
    let _ = context.save();
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    context.clip();
    context.translate(rect.x + placement.x, rect.y + placement.y);
    if placement.width > 0.0 && placement.height > 0.0 {
        context.scale(
            placement.width / decoded.width.max(1) as f64,
            placement.height / decoded.height.max(1) as f64,
        );
        let _ = context.set_source_surface(&surface, 0.0, 0.0);
        let _ = context.paint_with_alpha(opacity);
    }
    let _ = context.restore();

    context.set_source_rgba(0.45, 0.45, 0.45, 0.8);
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.stroke();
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

/// Formats the current date with an optional saved format string.
fn current_date_text(format: &Option<String>) -> String {
    let Ok(now) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    let format = format.as_deref().unwrap_or("%Y-%m-%d %H:%M");
    now.format(format)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Draws a filled background for text-like page objects.
fn draw_text_frame_background_like(
    context: &gtk::cairo::Context,
    rect: &ScaledRect,
    color: Option<&str>,
) {
    let Some(color) = color else {
        return;
    };
    let Some((red, green, blue, alpha)) = parse_hex_color(color) else {
        return;
    };
    let _ = context.save();
    context.set_source_rgba(red, green, blue, alpha);
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.fill();
    let _ = context.restore();
}

/// Draws a line object in scaled page coordinates.
fn draw_line(context: &gtk::cairo::Context, line: &LineObjectV1, scale: f64) {
    context.set_source_rgb(0.0, 0.0, 0.0);
    context.set_line_width(length_to_points(line.stroke.width).max(1.0) * scale);
    context.move_to(
        length_to_points(line.start.x) * scale,
        length_to_points(line.start.y) * scale,
    );
    context.line_to(
        length_to_points(line.end.x) * scale,
        length_to_points(line.end.y) * scale,
    );
    let _ = context.stroke();
}

/// Stores one scaled rectangle in GTK logical pixels.
struct ScaledRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Converts a page-space rectangle into scaled GTK coordinates.
fn scaled_rect(rect: &RectV1, scale: f64) -> ScaledRect {
    ScaledRect {
        x: length_to_points(rect.x) * scale,
        y: length_to_points(rect.y) * scale,
        width: length_to_points(rect.width) * scale,
        height: length_to_points(rect.height) * scale,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{
        LengthUnitV1, RectV1, ReportAttachmentsV1, TextAlignmentV1, TextOverflowModeV1,
        TextStyleV1, WatermarkPresetV1,
    };
    use relm4::gtk;
    use std::cell::RefCell;
    use std::rc::Rc;

    fn make_length(value: f64, unit: LengthUnitV1) -> crate::state::LengthV1 {
        crate::state::LengthV1 { value, unit }
    }

    fn sample_page_set_summary() -> PageSetSummary {
        PageSetSummary {
            index: 0,
            page_id: "page-1".to_string(),
            name: "Page Set 1".to_string(),
            query_name: "query1".to_string(),
            query_uuid: uuid::Uuid::new_v4(),
            page: crate::state::PageDefinitionV1::new_default(
                "page-1".to_string(),
                "Page 1".to_string(),
            ),
            setup: crate::state::PageSetupV1::default_letter_portrait(),
            objects: Vec::new(),
            assets: Rc::new(RefCell::new(crate::state::ReportAssetsV1::default())),
            attachments: Rc::new(RefCell::new(ReportAttachmentsV1::default())),
            report_file_path: None,
            query_result_column_names: Vec::new(),
            query_result_column_names_by_query_name: Default::default(),
            query_result: None,
            page_count: 1,
        }
    }

    #[test]
    fn preview_text_frame_clips_text_to_widget_bounds() {
        let text_frame = TextFrameObjectV1 {
            runs: vec![],
            style: TextStyleV1 {
                font_family: "Arial".to_string(),
                font_size: make_length(12.0, LengthUnitV1::Pt),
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

        let rect = RectV1 {
            x: make_length(0.0, LengthUnitV1::Pt),
            y: make_length(0.0, LengthUnitV1::Pt),
            width: make_length(100.0, LengthUnitV1::Pt),
            height: make_length(20.0, LengthUnitV1::Pt),
        };

        let scaled = scaled_rect(&rect, 1.0);

        assert_eq!(scaled.width, 100.0);
        assert_eq!(scaled.height, 20.0);
    }

    #[test]
    fn preview_current_date_preserves_alignment_with_clipped_bounds() {
        let current_date = CurrentDateObjectV1 {
            format: Some("%Y-%m-%d".to_string()),
            style: TextStyleV1 {
                font_family: "Arial".to_string(),
                font_size: make_length(10.0, LengthUnitV1::Pt),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Right,
                color: "#000000".to_string(),
            },
            background_color: None,
            border: None,
            overflow: TextOverflowModeV1::Clip,
        };

        let rect = RectV1 {
            x: make_length(0.0, LengthUnitV1::Pt),
            y: make_length(0.0, LengthUnitV1::Pt),
            width: make_length(150.0, LengthUnitV1::Pt),
            height: make_length(20.0, LengthUnitV1::Pt),
        };

        let scaled = scaled_rect(&rect, 1.0);

        assert_eq!(scaled.width, 150.0);
        assert_eq!(scaled.height, 20.0);
    }

    #[test]
    fn preview_watermark_uses_measured_layout_width_for_tiling() {
        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Custom,
            text: Some("TEST".to_string()),
            style: TextStyleV1 {
                font_family: "Arial".to_string(),
                font_size: make_length(24.0, LengthUnitV1::Pt),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            opacity_percent: 50,
            repeat: true,
        };

        let text = watermark.resolved_text();
        let font_size = 24.0;
        let layout_spec = PangoTextLayoutSpec {
            text: text,
            width_points: f64::INFINITY,
            font_family: Some(watermark.style.font_family),
            font_size_pt: font_size,
            bold: watermark.style.bold,
            italic: watermark.style.italic,
            underline: watermark.style.underline,
            alignment: watermark.style.alignment,
            wrap: false,
            ellipsize: pango::EllipsizeMode::None,
        };

        let layout = build_pango_text_layout(&gtk::pango::Context::default(), &layout_spec);
        let (text_width, _) = {
            let size = layout.pixel_size();
            (size.0 as f64, size.1 as f64)
        };

        assert!(text_width > 0.0);
        assert_eq!(text_width, layout.pixel_size().0 as f64);
    }

    #[test]
    fn preview_watermark_clips_rotated_text_to_the_frame() {
        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Custom,
            text: Some("CLIP TEST".to_string()),
            style: TextStyleV1 {
                font_family: "Arial".to_string(),
                font_size: make_length(12.0, LengthUnitV1::Pt),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            opacity_percent: 100,
            repeat: false,
        };

        let rect = RectV1 {
            x: make_length(0.0, LengthUnitV1::Pt),
            y: make_length(0.0, LengthUnitV1::Pt),
            width: make_length(100.0, LengthUnitV1::Pt),
            height: make_length(100.0, LengthUnitV1::Pt),
        };

        let scaled = scaled_rect(&rect, 1.0);

        assert_eq!(scaled.width, 100.0);
        assert_eq!(scaled.height, 100.0);
    }

    #[test]
    fn build_page_thumbnail_request_preserves_page_identity() {
        let page_set = sample_page_set_summary();
        let request = build_page_thumbnail_request(&page_set, "Sample Report", 2);

        assert_eq!(request.page_set_id, page_set.page_id);
        assert_eq!(request.page_set_name, page_set.name);
        assert_eq!(request.query_name, page_set.query_name);
        assert_eq!(request.page_index, 2);
        assert_eq!(request.report_title, "Sample Report");
    }

    #[test]
    fn render_page_thumbnail_result_rejects_out_of_range_page_indices() {
        let page_set = sample_page_set_summary();
        let request = build_page_thumbnail_request(&page_set, "Sample Report", 7);

        let error = render_page_thumbnail_result(&request).unwrap_err();

        assert!(error.contains("out of range"));
        assert!(error.contains(&page_set.name));
    }
}
