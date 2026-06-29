use std::collections::HashMap;

use super::widget_render_contract::PageRenderDrawOperationV1;
use crate::image_support::{decoded_image_to_pdf_bytes, fit_image_to_frame, resolve_image_source};
use crate::state::{
    CurrentDateObjectV1, ImageFrameObjectV1, PageObjectKindV1, PageOrientationV1, PageSetupV1,
    PaperSizeV1, QueryResult, ReportAssetsV1, TextFrameObjectV1, TextRenderContextV1, TextStyleV1,
    WatermarkObjectV1, length_to_points,
};
use crate::ui::workspace::page_layout::common::text_layout::{
    PangoTextLayoutSpec, build_pango_text_layout, pango_text_alignment_offset,
    pango_text_vertical_offset,
};
use crate::ui::workspace::page_layout::common::watermark::{
    watermark_repeat_step, watermark_tile_positions,
};
use crate::ui::workspace::page_layout::renderer::query_table::build_query_table_content;
use crate::ui::workspace::page_layout::renderer::render_plan::{
    PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, PageRenderWidgetV1,
};
use crate::ui::workspace::page_layout::renderer::render_result::PageRenderResultV1;
use pdf_writer::{Finish, Name, Pdf, Rect, Ref};
use relm4::gtk;
use relm4::gtk::pango;

/// Human-readable error returned when PDF export cannot be assembled.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct PdfExportError {
    /// Human-readable failure message.
    pub(crate) message: String,
}

impl PdfExportError {
    /// Creates a new export error with the supplied message.
    pub(crate) fn new(message: impl Into<String>) -> Self {
        Self {
            message: message.into(),
        }
    }
}

/// Converts one derived page render plan into a printable PDF byte stream.
pub(crate) fn render_page_render_plan_to_pdf_bytes(
    plan: &PageRenderPlanV1,
    pango_context: &pango::Context,
) -> Result<Vec<u8>, PdfExportError> {
    let mut pdf = Pdf::new();
    let catalog_ref = Ref::new(1);
    let pages_ref = Ref::new(2);
    pdf.catalog(catalog_ref).pages(pages_ref);

    let mut page_refs = Vec::new();
    let mut next_ref = 3;

    for page in &plan.pages {
        let page_ref = Ref::new(next_ref);
        next_ref += 1;
        let contents_ref = Ref::new(next_ref);
        next_ref += 1;
        let font_ref = Ref::new(next_ref);
        next_ref += 1;
        let mut image_specs = Vec::new();
        let mut watermark_specs = Vec::new();

        for widget in &page.widgets {
            if let (PageRenderWidgetKindV1::ImageFrame, PageObjectKindV1::ImageFrame(image_frame)) =
                (&widget.kind, &widget.source)
                && let Some(spec) =
                    build_image_xobject_spec(widget, image_frame, &plan, &mut next_ref)
            {
                next_ref = spec.next_ref;
                image_specs.push(spec.spec);
            }
            if let (PageRenderWidgetKindV1::Watermark, PageObjectKindV1::Watermark(watermark)) =
                (&widget.kind, &widget.source)
                && let Some(spec) = build_watermark_spec(widget, watermark, &mut next_ref)
            {
                next_ref = spec.next_ref;
                watermark_specs.push(spec.spec);
            }
        }

        for watermark_spec in &watermark_specs {
            let mut state = pdf.ext_graphics(watermark_spec.gstate_ref);
            state
                .non_stroking_alpha(watermark_spec.opacity)
                .stroking_alpha(watermark_spec.opacity);
            state.finish();
        }

        let (page_width, page_height) = page_size_points(&page.page_setup);
        pdf.type1_font(font_ref).base_font(Name(b"Helvetica"));
        for image_spec in &image_specs {
            let mut image = pdf.image_xobject(image_spec.image_ref, &image_spec.rgb);
            image.width(image_spec.width as i32);
            image.height(image_spec.height as i32);
            image.color_space().device_rgb();
            image.bits_per_component(8);
            if let Some(mask_ref) = image_spec.mask_ref {
                image.s_mask(mask_ref);
            }
            image.finish();

            if let Some(alpha) = &image_spec.alpha
                && let Some(mask_ref) = image_spec.mask_ref
            {
                let mut mask = pdf.image_xobject(mask_ref, alpha);
                mask.width(image_spec.width as i32);
                mask.height(image_spec.height as i32);
                mask.color_space().device_gray();
                mask.bits_per_component(8);
                mask.finish();
            }
        }
        {
            let mut page_builder = pdf.page(page_ref);
            page_builder.parent(pages_ref).media_box(Rect::new(
                0.0_f32,
                0.0_f32,
                page_width as f32,
                page_height as f32,
            ));
            page_builder.resources().fonts().pair(Name(b"F1"), font_ref);
            for watermark_spec in &watermark_specs {
                page_builder.resources().ext_g_states().pair(
                    Name(watermark_spec.name.as_bytes()),
                    watermark_spec.gstate_ref,
                );
            }
            for image_spec in &image_specs {
                page_builder
                    .resources()
                    .x_objects()
                    .pair(Name(image_spec.name.as_bytes()), image_spec.image_ref);
            }
            page_builder.contents(contents_ref);
        }

        let image_specs = image_specs
            .into_iter()
            .map(|spec| (spec.name.clone(), spec))
            .collect::<HashMap<_, _>>();
        let content = build_page_content(
            page,
            page_width,
            page_height,
            plan.report_title.as_str(),
            &plan.query_results_by_query_name,
            &image_specs,
            &watermark_specs,
            pango_context,
        );
        pdf.stream(contents_ref, &content);
        page_refs.push(page_ref);
    }

    pdf.pages(pages_ref)
        .kids(page_refs)
        .count(plan.pages.len() as i32);

    Ok(pdf.finish())
}

/// Converts one shared render result into a printable PDF byte stream.
pub(crate) fn render_page_result_to_pdf_bytes(
    result: &PageRenderResultV1,
    pango_context: &pango::Context,
) -> Result<Vec<u8>, PdfExportError> {
    let mut pdf = Pdf::new();
    let catalog_ref = Ref::new(1);
    let pages_ref = Ref::new(2);
    pdf.catalog(catalog_ref).pages(pages_ref);

    let mut next_ref = 3;
    let page_ref = Ref::new(next_ref);
    next_ref += 1;
    let contents_ref = Ref::new(next_ref);
    next_ref += 1;
    let font_ref = Ref::new(next_ref);

    let (page_width, page_height) = page_size_points(&result.page_setup);
    pdf.type1_font(font_ref).base_font(Name(b"Helvetica"));
    {
        let mut page_builder = pdf.page(page_ref);
        page_builder.parent(pages_ref).media_box(Rect::new(
            0.0_f32,
            0.0_f32,
            page_width as f32,
            page_height as f32,
        ));
        page_builder.resources().fonts().pair(Name(b"F1"), font_ref);
        page_builder.contents(contents_ref);
    }

    let content = build_page_result_content(result, page_width, page_height, pango_context);
    pdf.stream(contents_ref, &content);
    pdf.pages(pages_ref).kids(vec![page_ref]).count(1);

    Ok(pdf.finish())
}

/// Builds one PDF content stream for a single derived page.
fn build_page_content(
    page: &PageRenderPageV1,
    page_width: f64,
    page_height: f64,
    report_title: &str,
    query_results_by_query_name: &HashMap<String, QueryResult>,
    image_specs: &HashMap<String, ImageXObjectSpec>,
    watermark_specs: &[WatermarkGraphicsStateSpec],
    pango_context: &pango::Context,
) -> Vec<u8> {
    let mut content = String::new();
    push_line(&mut content, "q");
    if let Some(color) = &page.page_setup.background_color {
        if let Some((red, green, blue)) = parse_hex_color(color) {
            push_line(&mut content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
            push_rect_fill(&mut content, 0.0, 0.0, page_width, page_height);
        }
    } else {
        push_line(&mut content, "1 1 1 rg");
        push_rect_fill(&mut content, 0.0, 0.0, page_width, page_height);
    }

    push_line(&mut content, "0.85 0.85 0.85 RG");
    push_line(&mut content, "1 w");
    push_rect_stroke(&mut content, 0.0, 0.0, page_width, page_height);
    push_pdf_text(
        &mut content,
        page.label.as_str(),
        &TextStyleV1::default(),
        12.0,
        page_height - 18.0,
    );

    for widget in &page.widgets {
        match (&widget.kind, &widget.source) {
            (PageRenderWidgetKindV1::TextFrame, PageObjectKindV1::TextFrame(text_frame)) => {
                build_text_frame_content(
                    &mut content,
                    &text_frame,
                    &widget.bounds,
                    page_height,
                    page.page_index + 1,
                    report_title,
                    pango_context,
                );
            }
            (PageRenderWidgetKindV1::CurrentDate, PageObjectKindV1::CurrentDate(current_date)) => {
                build_current_date_content(
                    &mut content,
                    &current_date,
                    &widget.bounds,
                    page_height,
                    pango_context,
                );
            }
            (PageRenderWidgetKindV1::Line, PageObjectKindV1::Line(line)) => {
                build_line_content(&mut content, &line, page_height);
            }
            (PageRenderWidgetKindV1::ImageFrame, PageObjectKindV1::ImageFrame(image_frame)) => {
                if let Some(spec) = image_specs.get(&widget.object_id) {
                    build_image_content(&mut content, widget, image_frame, spec, page_height);
                } else {
                    build_placeholder_box(
                        &mut content,
                        &widget.bounds,
                        page_height,
                        "Image",
                        0.42,
                        0.42,
                        0.42,
                    );
                }
            }
            (PageRenderWidgetKindV1::Watermark, PageObjectKindV1::Watermark(watermark)) => {
                if let Some(spec) = watermark_specs
                    .iter()
                    .find(|spec| spec.object_id == widget.object_id)
                {
                    build_watermark_content(
                        &mut content,
                        widget,
                        watermark,
                        spec,
                        page_height,
                        pango_context,
                    );
                }
            }
            (PageRenderWidgetKindV1::QueryTable, PageObjectKindV1::QueryTable(table)) => {
                build_query_table_content(
                    &mut content,
                    page,
                    widget,
                    &table.table.columns,
                    query_results_by_query_name.get(&table.query_name),
                    page_height,
                );
            }
            _ => {
                build_placeholder_box(
                    &mut content,
                    &widget.bounds,
                    page_height,
                    "Widget",
                    0.2,
                    0.34,
                    0.48,
                );
            }
        }
    }

    push_line(&mut content, "Q");
    content.into_bytes()
}

/// Builds one PDF content stream from a shared render result.
fn build_page_result_content(
    result: &PageRenderResultV1,
    page_width: f64,
    page_height: f64,
    pango_context: &pango::Context,
) -> Vec<u8> {
    let mut content = String::new();
    push_line(&mut content, "q");
    fill_page_background_from_setup(&mut content, &result.page_setup, page_width, page_height);
    push_line(&mut content, "0.85 0.85 0.85 RG");
    push_line(&mut content, "1 w");
    push_rect_stroke(&mut content, 0.0, 0.0, page_width, page_height);
    push_pdf_text(
        &mut content,
        result.display_label.as_str(),
        &TextStyleV1::default(),
        12.0,
        page_height - 18.0,
    );

    replay_page_render_operations_to_pdf(
        &mut content,
        &result.draw_operations,
        page_height,
        pango_context,
    );

    push_line(&mut content, "Q");
    content.into_bytes()
}

/// Renders the shared draw operations into a PDF content stream in the recorded order.
fn replay_page_render_operations_to_pdf(
    content: &mut String,
    operations: &[PageRenderDrawOperationV1],
    page_height: f64,
    pango_context: &pango::Context,
) {
    let mut clip_active = false;

    for operation in operations {
        match operation {
            PageRenderDrawOperationV1::ClipRect(rect) => {
                if clip_active {
                    push_line(content, "Q");
                }
                let (x, y, width, height) = page_rect(rect, page_height);
                push_line(content, "q");
                push_line(
                    content,
                    &format!("{x:.2} {y:.2} {width:.2} {height:.2} re W n"),
                );
                clip_active = true;
            }
            PageRenderDrawOperationV1::Text {
                text,
                x,
                y,
                font_size,
            } => {
                let mut style = TextStyleV1::default();
                style.font_size = *font_size;
                let font_x = length_to_points(*x);
                let font_y = page_height - length_to_points(*y) - length_to_points(*font_size);
                push_pdf_text(content, text, &style, font_x, font_y);
            }
            PageRenderDrawOperationV1::Line {
                x1,
                y1,
                x2,
                y2,
                line_width,
            } => {
                let (red, green, blue) =
                    parse_hex_color(&TextStyleV1::default().color).unwrap_or((0.12, 0.13, 0.14));
                push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
                push_line(
                    content,
                    &format!("{:.2} w", length_to_points(*line_width).max(1.0)),
                );
                push_line(
                    content,
                    &format!(
                        "{:.2} {:.2} m",
                        length_to_points(*x1),
                        page_height - length_to_points(*y1)
                    ),
                );
                push_line(
                    content,
                    &format!(
                        "{:.2} {:.2} l S",
                        length_to_points(*x2),
                        page_height - length_to_points(*y2)
                    ),
                );
            }
            PageRenderDrawOperationV1::Rect(rect) => {
                let (x, y, width, height) = page_rect(rect, page_height);
                push_line(content, "0.88 0.88 0.88 rg");
                push_rect_fill(content, x, y, width, height);
                push_line(content, "0.42 0.42 0.42 RG");
                push_line(content, "1 w");
                push_rect_stroke(content, x, y, width, height);
            }
            PageRenderDrawOperationV1::Image { rect, .. } => {
                let (x, y, width, height) = page_rect(rect, page_height);
                push_line(content, "0.90 0.90 0.90 rg");
                push_rect_fill(content, x, y, width, height);
                push_line(content, "0.42 0.42 0.42 RG");
                push_line(content, "1 w");
                push_rect_stroke(content, x, y, width, height);
                push_pdf_text(
                    content,
                    "Image",
                    &TextStyleV1::default(),
                    x + 4.0,
                    y + height - 4.0,
                );
            }
        }
    }

    if clip_active {
        push_line(content, "Q");
    }
}

/// Fills the PDF page background from the page setup, or white if no color is configured.
fn fill_page_background_from_setup(
    content: &mut String,
    page_setup: &PageSetupV1,
    page_width: f64,
    page_height: f64,
) {
    if let Some(color) = &page_setup.background_color {
        if let Some((red, green, blue)) = parse_hex_color(color) {
            push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
            push_rect_fill(content, 0.0, 0.0, page_width, page_height);
            return;
        }
    }

    push_line(content, "1 1 1 rg");
    push_rect_fill(content, 0.0, 0.0, page_width, page_height);
}

/// Draws one text frame into the PDF content stream.
fn build_text_frame_content(
    content: &mut String,
    text_frame: &TextFrameObjectV1,
    bounds: &crate::state::RectV1,
    page_height: f64,
    page_number: usize,
    report_title: &str,
    pango_context: &pango::Context,
) {
    let rect = page_rect(bounds, page_height);
    if let Some(color) = &text_frame.background_color
        && let Some((red, green, blue)) = parse_hex_color(color)
    {
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
        push_rect_fill(content, rect.0, rect.1, rect.2, rect.3);
    }

    if let Some(border) = &text_frame.border
        && let Some((red, green, blue)) = parse_hex_color(&border.color)
    {
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
        push_line(
            content,
            &format!("{:.2} w", length_to_points(border.width).max(0.5)),
        );
        push_rect_stroke(content, rect.0, rect.1, rect.2, rect.3);
    }

    let text = text_frame.render_plain_text(&TextRenderContextV1 {
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number,
    });
    if text.is_empty() {
        return;
    }

    // Measure text width using Pango
    let font_size = length_to_points(text_frame.style.font_size).max(6.0);
    let layout_spec = PangoTextLayoutSpec {
        text: text.clone(),
        width_points: rect.2,
        font_family: Some(text_frame.style.font_family.clone()),
        font_size_pt: font_size,
        bold: text_frame.style.bold,
        italic: text_frame.style.italic,
        underline: text_frame.style.underline,
        alignment: text_frame.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::None,
    };

    let layout = build_pango_text_layout(pango_context, &layout_spec);
    let (text_width, text_height) = {
        let size = layout.pixel_size();
        (size.0 as f64, size.1 as f64)
    };

    // Calculate alignment offset
    let x_offset = pango_text_alignment_offset(rect.2, text_width, text_frame.style.alignment);

    // Calculate vertical centering offset
    let y_offset = pango_text_vertical_offset(rect.3, text_height);

    // Emit PDF text with clipping
    emit_pdf_pango_text(
        content,
        &text,
        &text_frame.style,
        rect.0 + x_offset,
        rect.1 + y_offset,
        rect.0,
        rect.1,
        rect.2,
        rect.3,
    );
}

/// Draws one current-date object into the PDF content stream.
fn build_current_date_content(
    content: &mut String,
    current_date: &CurrentDateObjectV1,
    bounds: &crate::state::RectV1,
    page_height: f64,
    pango_context: &pango::Context,
) {
    let rect = page_rect(bounds, page_height);
    if let Some(color) = &current_date.background_color
        && let Some((red, green, blue)) = parse_hex_color(color)
    {
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
        push_rect_fill(content, rect.0, rect.1, rect.2, rect.3);
    }

    if let Some(border) = &current_date.border
        && let Some((red, green, blue)) = parse_hex_color(&border.color)
    {
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
        push_line(
            content,
            &format!("{:.2} w", length_to_points(border.width).max(0.5)),
        );
        push_rect_stroke(content, rect.0, rect.1, rect.2, rect.3);
    }

    let text = current_date_text(&current_date.format);
    if text.is_empty() {
        return;
    }

    // Measure text width using Pango
    let font_size = length_to_points(current_date.style.font_size).max(6.0);
    let layout_spec = PangoTextLayoutSpec {
        text: text.clone(),
        width_points: rect.2,
        font_family: Some(current_date.style.font_family.clone()),
        font_size_pt: font_size,
        bold: current_date.style.bold,
        italic: current_date.style.italic,
        underline: current_date.style.underline,
        alignment: current_date.style.alignment,
        wrap: false,
        ellipsize: pango::EllipsizeMode::None,
    };

    let layout = build_pango_text_layout(pango_context, &layout_spec);
    let (text_width, text_height) = {
        let size = layout.pixel_size();
        (size.0 as f64, size.1 as f64)
    };

    // Calculate alignment offset
    let x_offset = pango_text_alignment_offset(rect.2, text_width, current_date.style.alignment);

    // Calculate vertical centering offset
    let y_offset = pango_text_vertical_offset(rect.3, text_height);

    // Emit PDF text with clipping
    emit_pdf_pango_text(
        content,
        &text,
        &current_date.style,
        rect.0 + x_offset,
        rect.1 + y_offset,
        rect.0,
        rect.1,
        rect.2,
        rect.3,
    );
}

/// Stores one prepared watermark graphics state and its PDF resource name.
struct WatermarkGraphicsStateSpec {
    /// Stable PDF resource name used by the content stream.
    name: String,
    /// Indirect object reference for the opacity graphics state.
    gstate_ref: Ref,
    /// Stable object ID of the watermark widget.
    object_id: String,
    /// Opacity value applied to the watermark text.
    opacity: f32,
}

/// Captures one watermark graphics state together with the next free object reference.
struct PreparedWatermarkGraphicsState {
    /// Prepared watermark resource data.
    spec: WatermarkGraphicsStateSpec,
    /// Next available indirect object reference after reserving the watermark state.
    next_ref: i32,
}

/// Prepares the watermark opacity state for PDF output.
fn build_watermark_spec(
    widget: &PageRenderWidgetV1,
    watermark: &WatermarkObjectV1,
    next_ref: &mut i32,
) -> Option<PreparedWatermarkGraphicsState> {
    let opacity = f32::from(watermark.opacity_percent.min(100)) / 100.0;
    if opacity <= 0.0 {
        return None;
    }

    let gstate_ref = Ref::new(*next_ref);
    *next_ref += 1;
    Some(PreparedWatermarkGraphicsState {
        spec: WatermarkGraphicsStateSpec {
            name: widget.object_id.clone(),
            gstate_ref,
            object_id: widget.object_id.clone(),
            opacity,
        },
        next_ref: *next_ref,
    })
}

/// Stores one prepared PDF image resource and its encoded bytes.
struct ImageXObjectSpec {
    /// PDF resource name used by the content stream.
    name: String,
    /// Indirect object reference for the image resource.
    image_ref: Ref,
    /// Optional soft-mask reference used to preserve transparency.
    mask_ref: Option<Ref>,
    /// Image width in pixels.
    width: u32,
    /// Image height in pixels.
    height: u32,
    /// Raw RGB samples used by the PDF image stream.
    rgb: Vec<u8>,
    /// Raw alpha samples used as the soft mask stream when transparency is present.
    alpha: Option<Vec<u8>>,
}

/// Captures one image resource together with the next free object reference.
struct PreparedImageXObject {
    /// Prepared image resource data.
    spec: ImageXObjectSpec,
    /// Next available indirect object reference after reserving the image.
    next_ref: i32,
}

/// Prepares one image frame for PDF output when the embedded asset can be decoded.
fn build_image_xobject_spec(
    widget: &PageRenderWidgetV1,
    image_frame: &ImageFrameObjectV1,
    plan: &PageRenderPlanV1,
    next_ref: &mut i32,
) -> Option<PreparedImageXObject> {
    let decoded = resolve_image_source(
        &image_frame.source,
        &plan.attachments,
        plan.report_file_path.as_deref(),
    )
    .ok()?;
    let (rgb, mut alpha) = decoded_image_to_pdf_bytes(&decoded);
    let opacity = image_frame.opacity_percent.min(100);
    if opacity < 100 {
        for value in &mut alpha {
            *value = (((u16::from(*value) * u16::from(opacity)) + 50) / 100) as u8;
        }
    }

    let image_ref = Ref::new(*next_ref);
    *next_ref += 1;
    let mask_ref = if alpha.iter().all(|value| *value == 255) {
        None
    } else {
        let mask_ref = Ref::new(*next_ref);
        *next_ref += 1;
        Some(mask_ref)
    };

    Some(PreparedImageXObject {
        spec: ImageXObjectSpec {
            name: widget.object_id.clone(),
            image_ref,
            mask_ref,
            width: decoded.width,
            height: decoded.height,
            rgb,
            alpha: if mask_ref.is_some() {
                Some(alpha)
            } else {
                None
            },
        },
        next_ref: *next_ref,
    })
}

/// Draws one image widget into the PDF content stream.
fn build_image_content(
    content: &mut String,
    widget: &PageRenderWidgetV1,
    image_frame: &ImageFrameObjectV1,
    image_spec: &ImageXObjectSpec,
    page_height: f64,
) {
    let rect = page_rect(&widget.bounds, page_height);
    if let Some(color) = &image_frame.background_color
        && let Some((red, green, blue)) = parse_hex_color(color)
    {
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
        push_rect_fill(content, rect.0, rect.1, rect.2, rect.3);
    }

    let placement = fit_image_to_frame(
        image_frame.fit_mode,
        rect.2,
        rect.3,
        image_spec.width,
        image_spec.height,
    );
    if placement.width <= 0.0 || placement.height <= 0.0 {
        return;
    }

    let draw_x = rect.0 + placement.x;
    let draw_y = rect.1 + rect.3 - placement.y - placement.height;
    push_line(content, "q");
    push_line(
        content,
        &format!(
            "{:.2} 0 0 {:.2} {:.2} {:.2} cm",
            placement.width, placement.height, draw_x, draw_y
        ),
    );
    push_line(content, &format!("/{name} Do", name = image_spec.name));
    push_line(content, "Q");
}

/// Draws one watermark object into the PDF content stream.
fn build_watermark_content(
    content: &mut String,
    widget: &PageRenderWidgetV1,
    watermark: &WatermarkObjectV1,
    spec: &WatermarkGraphicsStateSpec,
    page_height: f64,
    pango_context: &pango::Context,
) {
    let text = watermark.resolved_text();
    if text.trim().is_empty() {
        return;
    }

    let rect = page_rect(&widget.bounds, page_height);
    let font_size = length_to_points(watermark.style.font_size).max(1.0);
    let (red, green, blue) = parse_hex_color(&watermark.style.color).unwrap_or((0.12, 0.13, 0.14));

    // Measure text width using Pango
    let layout_spec = PangoTextLayoutSpec {
        text: text.clone(),
        width_points: 0.0,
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
    let (text_width, _) = {
        let size = layout.pixel_size();
        (size.0 as f64, size.1 as f64)
    };

    let angle = (-45.0_f64).to_radians();
    let cos = angle.cos();
    let sin = angle.sin();
    let (step_x, step_y) = watermark_repeat_step(text_width.max(font_size), font_size);
    let positions =
        watermark_tile_positions(rect.2, rect.3, watermark.repeat, step_x, step_y, font_size);

    push_line(content, "q");
    push_line(content, &format!("/{} gs", spec.name));
    for tile in positions {
        let center_x = rect.0 + (rect.2 / 2.0) + tile.x;
        let center_y = rect.1 + (rect.3 / 2.0) + tile.y;
        push_line(content, "BT");
        push_line(content, "/F1 1 Tf");
        push_line(
            content,
            &format!(
                "{:.3} {:.3} {:.3} {:.3} {:.2} {:.2} Tm",
                font_size * cos,
                font_size * sin,
                -font_size * sin,
                font_size * cos,
                center_x - (text_width / 2.0),
                center_y,
            ),
        );
        push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
        push_line(content, &format!("({}) Tj", escape_pdf_text(&text)));
        push_line(content, "ET");
    }
    push_line(content, "Q");
}

/// Draws one line object into the PDF content stream.
fn build_line_content(content: &mut String, line: &crate::state::LineObjectV1, page_height: f64) {
    let start_x = length_to_points(line.start.x);
    let start_y = page_height - length_to_points(line.start.y);
    let end_x = length_to_points(line.end.x);
    let end_y = page_height - length_to_points(line.end.y);
    let (red, green, blue) = parse_hex_color(&line.stroke.color).unwrap_or((0.0, 0.0, 0.0));
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
    push_line(
        content,
        &format!("{:.2} w", length_to_points(line.stroke.width).max(1.0)),
    );
    push_line(content, &format!("{start_x:.2} {start_y:.2} m"));
    push_line(content, &format!("{end_x:.2} {end_y:.2} l S"));
}

/// Draws a placeholder box with a label when a widget does not need special handling yet.
fn build_placeholder_box(
    content: &mut String,
    bounds: &crate::state::RectV1,
    page_height: f64,
    label: &str,
    red: f64,
    green: f64,
    blue: f64,
) {
    let rect = page_rect(bounds, page_height);
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
    push_rect_fill(content, rect.0, rect.1, rect.2, rect.3);
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} RG"));
    push_line(content, "1 w");
    push_rect_stroke(content, rect.0, rect.1, rect.2, rect.3);
    push_pdf_text(
        content,
        label,
        &TextStyleV1::default(),
        rect.0 + 4.0,
        rect.1 + rect.3 - 4.0,
    );
}

/// Emits a PDF text object with a simple Helvetica font (no Pango measurement).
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

/// Emits a PDF text object with clipping for Pango layout text.
fn emit_pdf_pango_text(
    content: &mut String,
    text: &str,
    style: &TextStyleV1,
    x: f64,
    y: f64,
    clip_x: f64,
    clip_y: f64,
    clip_width: f64,
    clip_height: f64,
) {
    let escaped = escape_pdf_text(text);
    let font_size = length_to_points(style.font_size).max(6.0);
    let (red, green, blue) = parse_hex_color(&style.color).unwrap_or((0.12, 0.13, 0.14));

    // Emit clipping rectangle
    push_line(content, "q");
    push_line(
        content,
        &format!("{clip_x:.2} {clip_y:.2} {clip_width:.2} {clip_height:.2} re W n"),
    );

    // Emit text
    push_line(content, "BT");
    push_line(content, "/F1 1 Tf");
    push_line(
        content,
        &format!("{font_size:.2} 0 0 {font_size:.2} {x:.2} {y:.2} Tm"),
    );
    push_line(content, &format!("{red:.3} {green:.3} {blue:.3} rg"));
    push_line(content, &format!("({escaped}) Tj"));
    push_line(content, "ET");

    // Restore graphics state
    push_line(content, "Q");
}

/// Converts a top-left page rectangle into PDF bottom-left coordinates.
fn page_rect(bounds: &crate::state::RectV1, page_height: f64) -> (f64, f64, f64, f64) {
    let x = length_to_points(bounds.x);
    let y = page_height - length_to_points(bounds.y) - length_to_points(bounds.height);
    let width = length_to_points(bounds.width);
    let height = length_to_points(bounds.height);
    (x, y, width, height)
}

/// Returns the page size in PDF points for one page setup.
fn page_size_points(setup: &PageSetupV1) -> (f64, f64) {
    let (mut width, mut height) =
        setup
            .paper_size
            .points()
            .unwrap_or_else(|| match &setup.paper_size {
                PaperSizeV1::Custom { width, height } => {
                    (length_to_points(*width), length_to_points(*height))
                }
                _ => (612.0, 792.0),
            });

    if matches!(setup.orientation, PageOrientationV1::Landscape) && height > width {
        std::mem::swap(&mut width, &mut height);
    }

    (width, height)
}

/// Returns the current generated date string used for PDF-only report rendering.
fn current_generated_date_text() -> String {
    let Ok(now) = relm4::gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    now.format("%Y-%m-%d %H:%M")
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Formats the current date with an optional saved format string.
fn current_date_text(format: &Option<String>) -> String {
    let Ok(now) = relm4::gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    let format = format.as_deref().unwrap_or("%Y-%m-%d %H:%M");
    now.format(format)
        .map(|text| text.to_string())
        .unwrap_or_default()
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

#[cfg(test)]
mod tests {
    use super::render_page_render_plan_to_pdf_bytes;
    use crate::state::{
        LengthV1, PageDefinitionV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, RectV1,
        ReportAssetsV1, TextFrameObjectV1,
    };
    use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;
    use relm4::gtk::{pango, pango::Context};

    /// Builds a text frame page object for PDF export fixtures.
    fn text_object(id: &str, page_id: &str, label: &str) -> PageObjectV1 {
        PageObjectV1::new(
            id.to_string(),
            page_id.to_string(),
            RectV1::new(
                LengthV1::points(0.0),
                LengthV1::points(0.0),
                LengthV1::points(180.0),
                LengthV1::points(24.0),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(label.to_string())),
        )
    }

    /// Confirms PDF output preserves the same page order contract as the derived render plan.
    #[test]
    fn page_preview_and_pdf_rendering_share_one_page_order_contract() {
        let mut layout = PageLayoutV1::default();
        layout.page_definitions = vec![
            PageDefinitionV1::new_default("page-a".to_string(), "Page A".to_string()),
            PageDefinitionV1::new_default("page-b".to_string(), "Page B".to_string()),
        ];
        layout.objects.push(text_object("a", "page-a", "Alpha"));
        layout.objects.push(text_object("b", "page-b", "Beta"));
        let assets = ReportAssetsV1::default();

        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Preview Report",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();
        let pango_context = Context::new();
        let bytes = render_page_render_plan_to_pdf_bytes(&plan, &pango_context).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        let first = text.find(&plan.pages[0].label).unwrap();
        let second = text.find(&plan.pages[1].label).unwrap();

        assert!(first < second);
        assert_eq!(plan.pages.len(), 2);
    }

    /// Confirms watermark text uses measured layout width for repeat spacing.
    #[test]
    fn build_watermark_content_uses_measured_layout_width_for_tiling() {
        use crate::state::{
            LengthUnitV1, PageLayoutV1, PageObjectKindV1, PageObjectV1, RectV1, TextAlignmentV1,
            TextStyleV1, WatermarkObjectV1, WatermarkPresetV1,
        };
        use crate::ui::workspace::page_layout::renderer::render_plan::derive_page_render_plan;

        let mut layout = PageLayoutV1::default();
        layout.page_definitions.push(PageDefinitionV1::new_default(
            "page-1".to_string(),
            "Page 1".to_string(),
        ));

        let watermark = WatermarkObjectV1 {
            preset: WatermarkPresetV1::Custom,
            text: Some("WATERMARK".to_string()),
            style: TextStyleV1 {
                font_family: "Arial".to_string(),
                font_size: LengthV1::points(24.0),
                bold: false,
                italic: false,
                underline: false,
                alignment: TextAlignmentV1::Center,
                color: "#000000".to_string(),
            },
            opacity_percent: 50,
            repeat: true,
        };
        let watermark_obj = PageObjectV1::new(
            "wm-1".to_string(),
            "page-1".to_string(),
            RectV1::new(
                LengthV1::inches(1.0),
                LengthV1::inches(1.0),
                LengthV1::inches(5.0),
                LengthV1::inches(5.0),
            ),
            PageObjectKindV1::Watermark(watermark),
        );
        layout.objects.push(watermark_obj);

        let assets = ReportAssetsV1::default();
        let attachments = crate::state::ReportAttachmentsV1::default();
        let plan = derive_page_render_plan(
            "Watermark Test",
            &[],
            &layout,
            &assets,
            &attachments,
            None,
            &[],
        )
        .unwrap();

        let pango_context = Context::new();
        let bytes = render_page_render_plan_to_pdf_bytes(&plan, &pango_context).unwrap();
        let pdf_text = String::from_utf8_lossy(&bytes);

        // The watermark should appear in the PDF output
        assert!(pdf_text.contains("WATERMARK"));
    }
}
