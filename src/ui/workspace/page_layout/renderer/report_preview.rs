//! The picture of a report that is saved in its file.
//!
//! The picture is what file managers show as the thumbnail of the file, so it is drawn to be recognised at a glance:
//! it is the first page of the first page set, or, for a report that has only a table, the table. It is drawn from the
//! report itself and not copied from the window, so it does not depend on what the user was looking at, and it is
//! drawn under a redaction policy (see [`super::redaction`]) so that the data in it need not leave with the file.
//!
//! # Size
//!
//! No platform wants an exact size. Linux, Windows and macOS all ask for a largest size and take a picture that fits
//! inside it, with its own proportions, and none of them enlarges a picture. The picture is therefore saved at the
//! largest size that any of them asks for, [`LONG_EDGE_PX`] on its long side, and each thumbnailer scales it down.
//!
//! The proportions are those of the page: a portrait page gives a portrait picture, a landscape page a landscape one,
//! and a square page a square one. A page of very unusual proportions, such as one that is a hundred times wider than
//! it is high, would give a picture too thin to see, so the short side is at least [`MIN_SHORT_EDGE_PX`] and the page
//! is drawn in the middle of a white picture of that size.
//!
//! A report that has nothing to draw gets a white page with the scarab of the application in the middle.

use std::io::Cursor;
use std::rc::Rc;

use image::{DynamicImage, ImageFormat, RgbaImage};
use relm4::gtk::cairo;
use uuid::Uuid;

use super::cairo_draw::{self, draw_result_table, measure_result_table};
use super::image_processing::{ImageRenderMode, enter_mode};
use super::pdf::page_size_points;
use super::redaction::{self, RedactionPolicy};
use super::render_plan::{PageRenderPageV1, PageRenderPlanV1, PageRenderWidgetKindV1, derive_page_render_plan};
use crate::state::{OpenReportState, PageLayoutV1, QueryResult, ReportLayout};
use crate::ui::workspace::page_layout::common::layout_adapter;
use crate::ui::workspace::page_layout::common::runtime::PageLayoutQueryRuntime;

/// The size of the long side of the picture, in pixels: the largest that a thumbnail is asked for (`xx-large` on
/// Linux, 1024 on Windows).
pub(crate) const LONG_EDGE_PX: u32 = 1024;
/// The shortest that the short side of the picture is, in pixels.
pub(crate) const MIN_SHORT_EDGE_PX: u32 = 256;

/// The size of a page of a letter-sized report that has nothing to draw, in points.
const BLANK_PAGE_POINTS: (f64, f64) = (612.0, 792.0);
/// How far inside a page its edge is left out when looking for a page that is blank, in pixels, so that the blending
/// of the edge with what is outside it is not taken for something drawn.
const BLANK_CHECK_INSET_PX: f64 = 2.0;
/// The border on the edge of the picture: how wide it is in pixels, how grey, and how opaque. It is drawn over the
/// picture, so the pixels it covers are part of the picture and not added to it.
const BORDER_PX: f64 = 3.0;
const BORDER_GREY: f64 = 0.5;
const BORDER_OPACITY: f64 = 0.6;
/// The scarab, which is drawn on a page that is blank. A small picture is enough: it is drawn small.
const SCARAB_PNG: &[u8] = include_bytes!("../../../../../packaging/icons/128x128.png");
/// How big the scarab is drawn, as a fraction of the short side of the page, and the bounds on its size in pixels.
const SCARAB_OF_PAGE: f64 = 0.3;
const SCARAB_MIN_PX: f64 = 48.0;
const SCARAB_MAX_PX: f64 = 256.0;

/// The picture that is saved with a report.
#[derive(Clone, Debug)]
pub(crate) struct SavedPreview {
    /// Width in pixels.
    pub(crate) width: u32,
    /// Height in pixels.
    pub(crate) height: u32,
    /// The picture as a PNG.
    pub(crate) png: Vec<u8>,
}

/// The size of the picture of something that is `width` by `height` (in any one unit): [`LONG_EDGE_PX`] on the long
/// side, and the proportions of the thing on the other, but not less than [`MIN_SHORT_EDGE_PX`].
pub(crate) fn canvas_size(width: f64, height: f64) -> (u32, u32) {
    if !(width.is_finite() && height.is_finite() && width > 0.0 && height > 0.0) {
        return (LONG_EDGE_PX, LONG_EDGE_PX);
    }
    let (long, short) = if width >= height { (width, height) } else { (height, width) };
    let short_px = ((f64::from(LONG_EDGE_PX) * short / long).round() as u32).clamp(MIN_SHORT_EDGE_PX, LONG_EDGE_PX);
    if width >= height { (LONG_EDGE_PX, short_px) } else { (short_px, LONG_EDGE_PX) }
}

/// Where something that is `content` big goes on a picture that is `canvas` pixels: as large as fits, in the middle.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Placement {
    /// Pixels per unit of the content.
    scale: f64,
    /// Where the top-left corner of the content is, in pixels.
    x: f64,
    y: f64,
    /// How big the content is, in pixels.
    width: f64,
    height: f64,
}

fn place(canvas: (u32, u32), content: (f64, f64)) -> Placement {
    let (canvas_width, canvas_height) = (f64::from(canvas.0), f64::from(canvas.1));
    let scale = (canvas_width / content.0).min(canvas_height / content.1);
    let (width, height) = (content.0 * scale, content.1 * scale);
    Placement { scale, x: (canvas_width - width) / 2.0, y: (canvas_height - height) / 2.0, width, height }
}

/// Whether every pixel of a rectangle of a picture is the same. `data` is cairo's rows of four-byte pixels, `stride`
/// bytes apart.
fn is_uniform(data: &[u8], stride: usize, canvas: (u32, u32), rect: (f64, f64, f64, f64)) -> bool {
    let (x0, y0) = (rect.0.ceil().max(0.0) as usize, rect.1.ceil().max(0.0) as usize);
    let (x1, y1) = ((rect.0 + rect.2).floor().max(0.0) as usize, (rect.1 + rect.3).floor().max(0.0) as usize);
    let (x1, y1) = (x1.min(canvas.0 as usize), y1.min(canvas.1 as usize));
    if x1 <= x0 || y1 <= y0 {
        return true;
    }
    let first = &data[y0 * stride + x0 * 4..][..4];
    (y0..y1).all(|y| data[y * stride + x0 * 4..][..(x1 - x0) * 4].chunks_exact(4).all(|pixel| pixel == first))
}

/// Draws the scarab in the middle of a rectangle of the picture.
fn draw_scarab(cr: &cairo::Context, placement: Placement) {
    let Ok(icon) = image::load_from_memory_with_format(SCARAB_PNG, ImageFormat::Png) else {
        return;
    };
    let icon = icon.to_rgba8();
    let (icon_width, icon_height) = icon.dimensions();
    // Cairo wants premultiplied pixels, blue first.
    let mut pixels = Vec::with_capacity(icon.as_raw().len());
    for pixel in icon.pixels() {
        let alpha = u32::from(pixel[3]);
        let premultiply = |channel: u8| (u32::from(channel) * alpha / 255) as u8;
        pixels.extend_from_slice(&[premultiply(pixel[2]), premultiply(pixel[1]), premultiply(pixel[0]), pixel[3]]);
    }
    let Ok(surface) = cairo::ImageSurface::create_for_data(pixels, cairo::Format::ARgb32, icon_width as i32, icon_height as i32, (icon_width * 4) as i32)
    else {
        return;
    };
    let side = (placement.width.min(placement.height) * SCARAB_OF_PAGE).clamp(SCARAB_MIN_PX, SCARAB_MAX_PX);
    let scale = side / f64::from(icon_width.max(icon_height));
    let _ = cr.save();
    cr.translate(
        placement.x + (placement.width - f64::from(icon_width) * scale) / 2.0,
        placement.y + (placement.height - f64::from(icon_height) * scale) / 2.0,
    );
    cr.scale(scale, scale);
    if cr.set_source_surface(&surface, 0.0, 0.0).is_ok() {
        cr.source().set_filter(cairo::Filter::Best);
        let _ = cr.paint();
    }
    let _ = cr.restore();
}

/// Draws the thin grey border on the edge of the picture, inside it, over what is there.
fn draw_border(cr: &cairo::Context, canvas: (u32, u32)) {
    let (width, height) = (f64::from(canvas.0), f64::from(canvas.1));
    let _ = cr.save();
    cr.set_source_rgba(BORDER_GREY, BORDER_GREY, BORDER_GREY, BORDER_OPACITY);
    // The outer rectangle with the inner one taken out of it, so that the border is one even layer of colour and
    // not two layers where a stroke would overlap itself.
    cr.set_fill_rule(cairo::FillRule::EvenOdd);
    cr.rectangle(0.0, 0.0, width, height);
    cr.rectangle(BORDER_PX, BORDER_PX, (width - BORDER_PX * 2.0).max(0.0), (height - BORDER_PX * 2.0).max(0.0));
    let _ = cr.fill();
    let _ = cr.restore();
}

/// Encodes the pixels of a surface that was painted white before anything was drawn on it as a PNG.
fn encode(surface: &mut cairo::ImageSurface, canvas: (u32, u32)) -> Result<SavedPreview, String> {
    surface.flush();
    let stride = surface.stride() as usize;
    let data = surface.data().map_err(|error| error.to_string())?;
    let mut rgba = Vec::with_capacity(canvas.0 as usize * canvas.1 as usize * 4);
    for row in 0..canvas.1 as usize {
        for pixel in data[row * stride..][..canvas.0 as usize * 4].chunks_exact(4) {
            // Cairo's pixels are premultiplied with blue first. Nothing here is transparent, since the picture
            // starts as white, but a pixel that is is laid on white all the same.
            let behind = 255 - u32::from(pixel[3]);
            let over_white = |channel: u8| (u32::from(channel) + behind).min(255) as u8;
            rgba.extend_from_slice(&[over_white(pixel[2]), over_white(pixel[1]), over_white(pixel[0]), 255]);
        }
    }
    let picture = RgbaImage::from_raw(canvas.0, canvas.1, rgba).ok_or("the picture has the wrong number of pixels")?;
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(picture).write_to(&mut png, ImageFormat::Png).map_err(|error| error.to_string())?;
    Ok(SavedPreview { width: canvas.0, height: canvas.1, png: png.into_inner() })
}

/// Draws something that is `content` big, as large as fits and in the middle of a white picture of `canvas` pixels.
/// When what `draw` drew is all one colour, the scarab is drawn on it.
fn render(canvas: (u32, u32), content: (f64, f64), draw: impl FnOnce(&cairo::Context)) -> Result<SavedPreview, String> {
    let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, canvas.0 as i32, canvas.1 as i32).map_err(|error| error.to_string())?;
    let placement = place(canvas, content);
    {
        let cr = cairo::Context::new(&surface).map_err(|error| error.to_string())?;
        cr.set_source_rgb(1.0, 1.0, 1.0);
        let _ = cr.paint();
        let _ = cr.save();
        cr.translate(placement.x, placement.y);
        cr.scale(placement.scale, placement.scale);
        cr.rectangle(0.0, 0.0, content.0, content.1);
        cr.clip();
        draw(&cr);
        let _ = cr.restore();
    }
    surface.flush();
    let blank = {
        let stride = surface.stride() as usize;
        let data = surface.data().map_err(|error| error.to_string())?;
        let inset = BLANK_CHECK_INSET_PX;
        is_uniform(
            &data,
            stride,
            canvas,
            (placement.x + inset, placement.y + inset, placement.width - inset * 2.0, placement.height - inset * 2.0),
        )
    };
    {
        let cr = cairo::Context::new(&surface).map_err(|error| error.to_string())?;
        if blank {
            draw_scarab(&cr, placement);
        }
        // Last, over everything, so that it is on the edge of the picture whatever the page is like.
        draw_border(&cr, canvas);
    }
    encode(&mut surface, canvas)
}

/// The picture of the first page of a render plan.
pub(crate) fn page_preview(plan: &PageRenderPlanV1, policy: Rc<dyn RedactionPolicy>) -> Result<SavedPreview, String> {
    sheet_preview(plan, 0, policy)
}

/// The picture of one sheet of a render plan, counted from 0.
fn sheet_preview(plan: &PageRenderPlanV1, sheet: usize, policy: Rc<dyn RedactionPolicy>) -> Result<SavedPreview, String> {
    let page = plan.pages.get(sheet).ok_or("the report has no page to draw")?;
    let (width, height) = page_size_points(&page.page_setup);
    // Pictures in a page are drawn as they are, with no rendering method applied, so that the drawing is finished
    // when it returns.
    let _images = enter_mode(ImageRenderMode::Thumbnail);
    let _policy = redaction::enter(policy);
    render(canvas_size(width, height), (width, height), |cr| cairo_draw::draw_page(cr, plan, page))
}

/// The picture of a table of results.
pub(crate) fn table_preview(result: &QueryResult, policy: Rc<dyn RedactionPolicy>) -> Result<Option<SavedPreview>, String> {
    let Some(metrics) = measure_result_table(result) else {
        return Ok(None);
    };
    let _policy = redaction::enter(policy);
    render(canvas_size(metrics.width, metrics.height), (metrics.width, metrics.height), |cr| draw_result_table(cr, result, &metrics)).map(Some)
}

/// The picture of a report that has nothing to draw: a white page with the scarab.
pub(crate) fn blank_preview() -> Result<SavedPreview, String> {
    render(canvas_size(BLANK_PAGE_POINTS.0, BLANK_PAGE_POINTS.1), BLANK_PAGE_POINTS, |_| {})
}

/// The render plan of one page set of a report, or `None` when the report has no such page set. Database names are
/// left empty unless `database_names` is set.
fn page_set_plan(report: &OpenReportState, page_set_id: Option<&str>, database_names: bool) -> Result<Option<PageRenderPlanV1>, String> {
    let definition = &report.report;
    let Some(layout) = definition.page_layout.as_ref().filter(|layout| !layout.page_definitions.is_empty()) else {
        return Ok(None);
    };
    let queries = definition.queries_for_storage();
    let names: Vec<String> = queries.iter().map(|query| query.name.clone()).collect();
    let uuids: Vec<Uuid> = queries.iter().map(|query| query.query_uuid).collect();
    let keys: Vec<String> = uuids.iter().map(|uuid| layout_adapter::query_key(*uuid)).collect();
    let results: Vec<Option<&QueryResult>> =
        (0..queries.len()).map(|index| report.query_states.get(index).and_then(|state| state.current_result.as_deref())).collect();
    // The page set is built as the page layout view builds it, so that a table with no columns saved yet shows the
    // columns of its data.
    let runtime = PageLayoutQueryRuntime::from_query_results(&keys, &results);
    let page_sets = layout_adapter::page_sets_from_layout(layout, &names, &uuids, &runtime, &definition.assets, &definition.attachments, report.file_path.as_deref());
    let Some(set) = page_sets.iter().find(|set| page_set_id.is_none_or(|id| set.page_id == id)) else {
        return Ok(None);
    };
    let one = PageLayoutV1 {
        page_setup: set.setup.clone(),
        page_definitions: vec![set.page.clone()],
        objects: if database_names { layout_adapter::objects_with_database_labels(&set.objects) } else { set.objects.clone() },
        ..PageLayoutV1::default()
    };
    derive_page_render_plan(&definition.title, &keys, &one, &definition.assets, &definition.attachments, report.file_path.as_deref(), &results)
        .map(Some)
        .map_err(|error| error.to_string())
}

/// The picture of the first page of the first page set of a report, or `None` when it has no page.
fn page_layout_preview(report: &OpenReportState, policy: Rc<dyn RedactionPolicy>) -> Result<Option<SavedPreview>, String> {
    page_set_plan(report, None, true)?.map(|plan| page_preview(&plan, policy)).transpose()
}

/// One page of a page set, counted from 1: where its widgets are, and a picture of it drawn under `policy`. Database
/// names are not drawn.
pub(crate) fn page_picture(
    report: &OpenReportState,
    page_set_id: &str,
    number: usize,
    policy: Rc<dyn RedactionPolicy>,
) -> Result<(serde_json::Value, SavedPreview), String> {
    let plan = page_set_plan(report, Some(page_set_id), false)?.ok_or("The report has no such page set.")?;
    let count = plan.pages.len();
    if number == 0 || number > count {
        return Err(format!("The page set has {count} page(s)."));
    }
    let facts = describe_page(&plan.pages[number - 1], number, count);
    Ok((facts, sheet_preview(&plan, number - 1, policy)?))
}

/// Where the widgets of a page are, in points, and which of them leave the page or its margins, or cover each other.
fn describe_page(page: &PageRenderPageV1, number: usize, count: usize) -> serde_json::Value {
    let (width, height) = page_size_points(&page.page_setup);
    let margins = &page.page_setup.margins;
    let points = crate::state::length_to_points;
    let inside = (points(margins.left), points(margins.top), width - points(margins.right), height - points(margins.bottom));
    let boxes: Vec<(&str, f64, f64, f64, f64)> = page
        .widgets
        .iter()
        .map(|widget| {
            let (x, y) = (points(widget.bounds.x), points(widget.bounds.y));
            (widget.object_id.as_str(), x, y, x + points(widget.bounds.width), y + points(widget.bounds.height))
        })
        .collect();
    // Lines and watermarks are laid over other things on purpose.
    let solid = |kind: PageRenderWidgetKindV1| !matches!(kind, PageRenderWidgetKindV1::Line | PageRenderWidgetKindV1::Watermark);
    let widgets: Vec<serde_json::Value> = page
        .widgets
        .iter()
        .zip(&boxes)
        .map(|(widget, &(id, left, top, right, bottom))| {
            let covers: Vec<&str> = page
                .widgets
                .iter()
                .zip(&boxes)
                .filter(|(other, (other_id, l, t, r, b))| {
                    solid(widget.kind) && solid(other.kind) && *other_id != id && *l < right && *r > left && *t < bottom && *b > top
                })
                .map(|(_, other)| other.0)
                .collect();
            let round = |value: f64| (value * 10.0).round() / 10.0;
            serde_json::json!({
                "widget_id": id,
                "kind": format!("{:?}", widget.kind),
                "x": round(left), "y": round(top), "width": round(right - left), "height": round(bottom - top),
                "off_the_page": left < 0.0 || top < 0.0 || right > width + 0.5 || bottom > height + 0.5,
                "in_the_margins": left < inside.0 - 0.5 || top < inside.1 - 0.5 || right > inside.2 + 0.5 || bottom > inside.3 + 0.5,
                "overlaps": covers,
                "continues_over_pages": widget.page_count,
            })
        })
        .collect();
    serde_json::json!({ "page": number, "page_count": count, "width_points": width, "height_points": height, "widgets": widgets })
}

/// The policy that the pictures saved with reports are drawn under: placeholder bars for the data. The one place that
/// chooses it, so that replacing it, or making it a preference, is a change here.
pub(crate) fn default_policy() -> Rc<dyn RedactionPolicy> {
    Rc::new(redaction::SkeletonPolicy::default())
}

/// The picture to save with a report: the first page, or the table, drawn under `policy`.
///
/// A report that has nothing to draw, or that cannot be drawn, gets the blank page. The window is never copied as a
/// stand-in, since it shows what the policy is there to keep out. `None` only when even that cannot be drawn.
pub(crate) fn preview_for_report(report: &OpenReportState, policy: Rc<dyn RedactionPolicy>) -> Option<SavedPreview> {
    let drawn = match report.report.layout {
        ReportLayout::Page => page_layout_preview(report, policy),
        ReportLayout::Table => match report.query_states.iter().find_map(|state| state.current_result.as_deref()) {
            Some(result) => table_preview(result, policy),
            None => Ok(None),
        },
    };
    match drawn {
        Ok(Some(preview)) => Some(preview),
        Ok(None) => blank_preview().ok(),
        Err(error) => {
            log::warn!("The preview of a report could not be drawn: {error}");
            blank_preview().ok()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::default_page_report::build_default_page_layout_for_query_with_uuid;
    use crate::ui::workspace::page_layout::renderer::redaction::{ShowEverything, SkeletonPolicy};

    fn decode(preview: &SavedPreview) -> RgbaImage {
        image::load_from_memory_with_format(&preview.png, ImageFormat::Png).unwrap().to_rgba8()
    }

    #[test]
    fn the_long_side_is_the_largest_size_and_the_short_side_keeps_the_proportions() {
        // Letter, portrait and landscape.
        assert_eq!(canvas_size(612.0, 792.0), (791, 1024));
        assert_eq!(canvas_size(792.0, 612.0), (1024, 791));
        assert_eq!(canvas_size(500.0, 500.0), (1024, 1024));
    }

    #[test]
    fn a_page_of_odd_proportions_gets_a_short_side_that_can_be_seen() {
        // 9999 by 1 inch, and the same standing up.
        assert_eq!(canvas_size(9999.0 * 72.0, 72.0), (1024, MIN_SHORT_EDGE_PX));
        assert_eq!(canvas_size(72.0, 9999.0 * 72.0), (MIN_SHORT_EDGE_PX, 1024));
        // Exactly 4:1 is as thin as it gets without help.
        assert_eq!(canvas_size(400.0, 100.0), (1024, 256));
        assert_eq!(canvas_size(401.0, 100.0), (1024, 256));
    }

    #[test]
    fn a_size_that_makes_no_sense_gives_a_square() {
        for (width, height) in [(0.0, 10.0), (10.0, 0.0), (-1.0, 5.0), (f64::NAN, 5.0), (5.0, f64::INFINITY)] {
            assert_eq!(canvas_size(width, height), (1024, 1024), "{width} x {height}");
        }
    }

    #[test]
    fn content_is_as_large_as_fits_and_in_the_middle() {
        // A thin page on its picture: as wide as the picture, and in the middle of its height.
        let thin = place((1024, 256), (9999.0, 1.0));
        assert!((thin.width - 1024.0).abs() < 1e-9);
        assert!(thin.height < 1.0);
        assert!((thin.y - (256.0 - thin.height) / 2.0).abs() < 1e-9);
        // A page of the proportions of its picture fills it.
        let full = place((791, 1024), (612.0, 792.0));
        assert!(full.x.abs() < 1.0 && full.y.abs() < 1.0);
    }

    #[test]
    fn a_rectangle_of_one_colour_is_uniform_and_one_pixel_of_another_is_not() {
        let (width, height) = (8usize, 6usize);
        let mut data = vec![255u8; width * height * 4];
        let rect = (0.0, 0.0, width as f64, height as f64);
        assert!(is_uniform(&data, width * 4, (8, 6), rect));
        data[(3 * width + 4) * 4] = 0;
        assert!(!is_uniform(&data, width * 4, (8, 6), rect));
        // Outside the rectangle that is looked at does not count.
        assert!(is_uniform(&data, width * 4, (8, 6), (0.0, 0.0, 3.0, 3.0)));
        // A rectangle with nothing in it is uniform.
        assert!(is_uniform(&data, width * 4, (8, 6), (2.0, 2.0, 0.0, 0.0)));
    }

    #[test]
    fn a_report_with_nothing_to_draw_gets_a_white_page_with_the_scarab() {
        let preview = blank_preview().unwrap();
        assert_eq!((preview.width, preview.height), (791, 1024));
        let picture = decode(&preview);
        assert_eq!(picture.dimensions(), (791, 1024));
        assert_eq!(picture.get_pixel(5, 5).0, [255, 255, 255, 255], "the page is white");
        let middle = picture.get_pixel(395, 512).0;
        assert_ne!(middle, [255, 255, 255, 255], "the scarab is in the middle");
        // Nothing is transparent.
        assert!(picture.pixels().all(|pixel| pixel[3] == 255));
    }

    #[test]
    fn the_picture_has_a_thin_grey_border_on_its_edge_and_only_there() {
        let picture = decode(&blank_preview().unwrap());
        let (width, height) = picture.dimensions();
        // White at 60% grey of 50%: 255 * 0.4 + 127.5 * 0.6.
        let grey = |pixel: [u8; 4]| pixel[..3].iter().all(|channel| (i32::from(*channel) - 179).abs() <= 2) && pixel[3] == 255;
        for (x, y) in [(0, 0), (width - 1, 0), (0, height - 1), (width - 1, height - 1), (width / 2, 0), (width / 2, 2), (0, height / 2), (width - 3, height / 2)] {
            assert!(grey(picture.get_pixel(x, y).0), "({x}, {y}) is {:?}", picture.get_pixel(x, y).0);
        }
        // Three pixels wide: the fourth is the page again.
        for (x, y) in [(3, 3), (width / 2, 3), (3, height / 2), (width - 4, height / 2), (width - 4, height - 4)] {
            assert_eq!(picture.get_pixel(x, y).0, [255, 255, 255, 255], "({x}, {y})");
        }
    }

    #[test]
    fn the_first_page_is_drawn_in_the_proportions_of_the_page() {
        let layout = build_default_page_layout_for_query_with_uuid(String::from("Orders"), None);
        let plan = derive_page_render_plan("Orders", &[String::from("query")], &layout, &Default::default(), &Default::default(), None, &[None]).unwrap();
        let preview = page_preview(&plan, Rc::new(ShowEverything)).unwrap();
        assert_eq!((preview.width, preview.height), (791, 1024), "letter, portrait");
        let picture = decode(&preview);
        // The title of the page is drawn, in dark text.
        assert!(picture.pixels().any(|pixel| pixel[0] < 100 && pixel[1] < 100 && pixel[2] < 100));
    }

    /// An open report with one query, whose result is `result`. A page report has the default page, with its table.
    fn open_report(layout: ReportLayout, result: Option<QueryResult>) -> OpenReportState {
        use crate::state::{QueryPart, ReportDefinition, ReportQuery};
        let query_uuid = ReportQuery::new_uuid();
        let query = ReportQuery {
            query_uuid,
            name: String::from("Orders"),
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            connection_name: None,
        };
        let definition = ReportDefinition {
            title: String::from("Orders"),
            description: None,
            author: None,
            sql_variant: String::from("Generic SQL"),
            query_text: String::from("select 1"),
            query_parts: QueryPart::from_query_text(String::from("select 1")),
            safe_mode: true,
            connection_name: None,
            queries: vec![query],
            selected_schema: None,
            page_layout: (layout == ReportLayout::Page).then(|| build_default_page_layout_for_query_with_uuid(String::from("Orders"), Some(query_uuid))),
            layout,
            assets: Default::default(),
            attachments: Default::default(),
            zoom_percent: 100.0,
            prompts: Vec::new(),
        };
        let mut state = OpenReportState::new(1, definition, None, None, None, false, std::collections::HashMap::new());
        state.query_states[0].current_result = result.map(std::sync::Arc::new);
        state
    }

    fn orders(rows: usize) -> QueryResult {
        use crate::state::{ResultCell, ResultColumn, ResultRow};
        QueryResult {
            columns: ["Customer", "City", "Total"].iter().map(|name| ResultColumn::new((*name).to_string(), None)).collect(),
            rows: (0..rows)
                .map(|row| ResultRow { values: vec![ResultCell::value(format!("Customer {row}")), ResultCell::value(String::from("Manchester")), ResultCell::value(format!("{}.50", row * 10))] })
                .collect(),
            row_count: rows,
        }
    }

    /// How many pixels of a picture, from row `from` down, are dark, as the text of a table is.
    fn dark_below(picture: &RgbaImage, from: u32) -> usize {
        picture.enumerate_pixels().filter(|(_, y, pixel)| *y >= from && pixel[0] < 100 && pixel[1] < 100 && pixel[2] < 100).count()
    }

    #[test]
    fn the_table_on_the_first_page_shows_its_data_only_where_the_policy_allows() {
        let report = open_report(ReportLayout::Page, Some(orders(20)));
        let shown = preview_for_report(&report, Rc::new(ShowEverything)).unwrap();
        let redacted = preview_for_report(&report, default_policy()).unwrap();
        assert_eq!((shown.width, shown.height), (791, 1024));
        assert_eq!((redacted.width, redacted.height), (791, 1024));
        // Below the title and the header of the page, which hold text that is the author's and stays, is the table.
        assert!(dark_below(&decode(&shown), 200) > 0, "the data of the table is drawn");
        assert_eq!(dark_below(&decode(&redacted), 200), 0, "none of it is, only bars");
    }

    #[test]
    fn a_report_that_is_only_a_table_gets_the_table_with_its_data_redacted() {
        let report = open_report(ReportLayout::Table, Some(orders(30)));
        let shown = preview_for_report(&report, Rc::new(ShowEverything)).unwrap();
        let redacted = preview_for_report(&report, default_policy()).unwrap();
        // Three columns of 30 rows is taller than it is wide, so it is a portrait picture.
        assert!(shown.height == LONG_EDGE_PX && shown.width < shown.height, "{}x{}", shown.width, shown.height);
        assert_eq!((shown.width, shown.height), (redacted.width, redacted.height));
        assert!(dark_below(&decode(&shown), 0) > 0);
        assert_eq!(dark_below(&decode(&redacted), 0), 0, "the table shows nothing of what it holds");
    }

    #[test]
    fn a_report_that_is_only_a_table_and_has_no_data_gets_the_blank_page() {
        let report = open_report(ReportLayout::Table, None);
        let preview = preview_for_report(&report, default_policy()).unwrap();
        assert_eq!((preview.width, preview.height), (791, 1024));
    }

    #[test]
    fn the_policy_that_draws_the_page_is_the_one_that_is_given() {
        let layout = build_default_page_layout_for_query_with_uuid(String::from("Orders"), None);
        let plan = derive_page_render_plan("Orders", &[String::from("query")], &layout, &Default::default(), &Default::default(), None, &[None]).unwrap();
        let shown = page_preview(&plan, Rc::new(ShowEverything)).unwrap();
        let redacted = page_preview(&plan, Rc::new(SkeletonPolicy::default())).unwrap();
        assert_eq!((shown.width, shown.height), (redacted.width, redacted.height));
        // And once the drawing is over the policy is out of force again.
        assert_eq!(redaction::treatment(redaction::Content::BodyCell), redaction::Treatment::Show);
    }

    /// A report with one table of `columns` columns and `rows` rows, and its render plan.
    fn table_plan(rows: usize, columns: usize) -> (QueryResult, PageRenderPlanV1) {
        use crate::state::{ResultCell, ResultColumn, ResultRow};
        let result = QueryResult {
            columns: (0..columns).map(|column| ResultColumn::new(format!("Column {column}"), None)).collect(),
            rows: (0..rows)
                .map(|row| ResultRow { values: (0..columns).map(|column| ResultCell::value(format!("Value {row} {column}"))).collect() })
                .collect(),
            row_count: rows,
        };
        let report = open_report(ReportLayout::Page, Some(result.clone()));
        let plan = page_set_plan(&report, None, false).expect("a plan").expect("the plan has pages");
        (result, plan)
    }

    #[test]
    fn the_pages_of_a_plan_share_the_rows_and_the_definition_of_their_table() {
        use crate::state::PageObjectKindV1;
        let (result, plan) = table_plan(400, 30);
        assert!(plan.pages.len() > 10);
        let shared = plan.query_results_by_query_id.values().next().expect("the plan has the result");
        assert!(shared.rows.shares_with(&result.rows), "the rows are not copied");
        let table_of = |page: &PageRenderPageV1| {
            page.widgets.iter().find(|widget| matches!(&*widget.source, PageObjectKindV1::QueryTable(_))).map(|widget| widget.source.clone())
        };
        let first = table_of(&plan.pages[0]).expect("a table");
        assert!(plan.pages.iter().filter_map(table_of).all(|table| std::sync::Arc::ptr_eq(&table, &first)));
        // The pages can be counted without making them.
        let report = open_report(ReportLayout::Page, Some(result.clone())).report;
        let uuids: Vec<Uuid> = report.queries.iter().map(|query| query.query_uuid).collect();
        let runtime = PageLayoutQueryRuntime::from_query_results(&[layout_adapter::query_key(uuids[0])], &[Some(&result)]);
        let layout = report.page_layout.as_ref().expect("a page layout");
        let sets = layout_adapter::page_sets_from_layout(layout, &[String::from("Orders")], &uuids, &runtime, &report.assets, &report.attachments, None);
        let count = |objects: &[crate::state::PageObjectV1]| {
            crate::ui::workspace::page_layout::renderer::render_plan::page_count_of(&sets[0].page.id, objects, |_| Some(&result))
        };
        assert_eq!(count(&sets[0].objects), plan.pages.len());
    }

    #[test]
    fn an_overview_shows_where_the_text_is_and_the_drawn_page_comes_with_a_copy() {
        use crate::ui::workspace::page_layout::renderer::cairo_draw::{
            render_page_bitmap, render_page_thumbnail, render_page_with_overview,
        };
        let (_, plan) = table_plan(200, 8);
        let dark = |bitmap: &crate::ui::workspace::page_layout::renderer::cairo_draw::PageBitmapV1| {
            // The average darkness of the page, from 0 to 255.
            let pixels = (0..bitmap.height as usize)
                .flat_map(|y| bitmap.pixels[y * bitmap.stride..][..bitmap.width as usize * 4].chunks(4));
            let (sum, count) = pixels.fold((0u64, 0u64), |(sum, count), pixel| (sum + 255 - u64::from(pixel[1]), count + 1));
            sum as f64 / count as f64
        };
        let (page, copy) = render_page_with_overview(&plan, 1, 816.0, Some(96)).expect("a page");
        let copy = copy.expect("a copy");
        assert_eq!((page.width, copy.width), (816, 96));
        assert_eq!(page.pixels, render_page_bitmap(&plan, 1, 816.0).expect("the page alone").pixels);
        let bars = render_page_thumbnail(&plan, 1, 96.0).expect("an overview");
        assert_eq!((bars.width, bars.height), (copy.width, copy.height));
        let (real, bars) = (dark(&copy), dark(&bars));
        assert!(bars > 1.0 && (bars / real - 1.0).abs() < 0.5, "the bars are {bars:.1} dark, and the page {real:.1}");
        assert!(render_page_with_overview(&plan, 1, 64.0, Some(96)).expect("a small page").1.is_none());
    }
}
