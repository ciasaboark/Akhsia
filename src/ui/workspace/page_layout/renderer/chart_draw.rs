//! Draws chart widgets onto a cairo context.
//!
//! A chart is drawn as an image of the library's own making, at a resolution suited to where it is
//! going: the screen at its current zoom, or about 300 dpi for a PDF. Making the image costs more
//! than painting it, so the last few are kept and reused while nothing about the chart changes.
//!
//! On the editor's canvas a chart is also drawn *responsively*: while its frame is being resized
//! the image made for the previous size is stretched to the new one, which costs one paint, and
//! the exact image is made on a worker thread once the size has stopped changing for a moment,
//! after which the canvas is redrawn. A chart drawn for the first time shows an empty frame until
//! its image is ready. Documents never stretch; they always get an image made for their exact
//! size, at once.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::time::Duration;

use relm4::gtk::cairo;
use relm4::gtk::{gio, glib};

use crate::chart_render::{LineChartInput, PRINT_PIXELS_PER_POINT, render_line_chart_png, sample_line_chart};
use crate::image_support::{DecodedImageV1, decoded_image_to_cairo_surface};
use super::chart_placeholder::{ChartPlaceholder, draw_placeholder};
use crate::state::{ChartObjectV1, ChartTypeV1, RectV1, length_to_points};

/// How many chart images are kept for reuse.
const CACHE_CAPACITY: usize = 12;

/// The lowest resolution a chart is drawn at, in pixels per point, so a chart shown very small is
/// still legible when the view is zoomed in afterwards.
const MIN_PIXELS_PER_POINT: f64 = 1.0;

/// How long the size of a chart must stay the same on the canvas before its exact image is made.
const SETTLE_DELAY: Duration = Duration::from_millis(200);

/// How long to wait before making the image of a chart that has never been drawn: none, since
/// nothing is changing.
const FIRST_DRAW_DELAY: Duration = Duration::ZERO;

/// How a chart is drawn when no image of exactly the right size is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChartDrawQuality {
    /// Make the image for exactly this size now. Used for documents and previews.
    Exact,
    /// Stretch the last image made for this chart if there is one, and make the exact image once
    /// the size has settled. Used while the user is editing on the canvas.
    Responsive,
}

/// What identifies one drawn chart image.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheKey {
    /// The chart's data and look, as text.
    content: String,
    /// The frame's size in points, as the bits of the two numbers, since the chart is laid out for it.
    frame_bits: (u64, u64),
    /// The image's size in pixels.
    pixels: (u32, u32),
}

/// A chart image that is waiting for its size to settle.
struct PendingChart {
    chart: ChartObjectV1,
    width_points: f64,
    height_points: f64,
    density: f64,
}

/// The timer that makes the exact image once the frame has stopped changing.
#[derive(Default)]
struct Settle {
    /// The newest request; an older one is replaced, so only the final size is ever made.
    pending: Option<PendingChart>,
    /// The timer waiting to make it.
    timer: Option<glib::Source>,
}

thread_local! {
    /// The charts drawn most recently on this thread, newest last.
    static CACHE: RefCell<VecDeque<(CacheKey, cairo::ImageSurface)>> = const { RefCell::new(VecDeque::new()) };
    /// The chart waiting for its size to settle.
    static SETTLE: RefCell<Settle> = RefCell::new(Settle::default());
}

/// Returns how many pixels a point of the frame should have: print resolution for documents, the
/// current scale for the screen.
fn pixels_per_point(cr: &cairo::Context) -> f64 {
    if is_document(cr) {
        return PRINT_PIXELS_PER_POINT;
    }
    let (dx, dy) = cr.user_to_device_distance(1.0, 0.0).unwrap_or((1.0, 0.0));
    dx.hypot(dy).clamp(MIN_PIXELS_PER_POINT, PRINT_PIXELS_PER_POINT)
}

/// Whether the context draws a document, which must never show a stretched chart.
///
/// A recording surface is not one: GTK gives a widget's draw function a context on a recording
/// surface, so that is the screen, and treating it as a document would make every canvas redraw
/// wait for a print-resolution chart.
fn is_document(cr: &cairo::Context) -> bool {
    matches!(cr.target().type_(), cairo::SurfaceType::Pdf | cairo::SurfaceType::Ps | cairo::SurfaceType::Svg)
}

/// Returns what a chart shows instead of a chart, or `None` when it can be drawn.
fn placeholder_for(chart: &ChartObjectV1) -> Option<ChartPlaceholder> {
    if chart.chart_type.is_none() {
        Some(ChartPlaceholder::ChooseType)
    } else if chart.series.is_empty() {
        Some(ChartPlaceholder::AddSeries)
    } else {
        None
    }
}

/// Returns the data a chart is drawn from.
///
/// The series' own data is not read yet, so a chart that has series shows sample data in the
/// shape of the chart type.
fn input_for(_chart: &ChartObjectV1) -> LineChartInput {
    sample_line_chart()
}

/// Returns what identifies a chart's content, apart from its size.
fn content_of(chart: &ChartObjectV1, input: &LineChartInput) -> String {
    format!("{:?}|{:?}", chart.chart_type, input)
}

/// Returns the key of the image for a chart of the given size.
fn key_for(chart: &ChartObjectV1, width_points: f64, height_points: f64, density: f64) -> CacheKey {
    CacheKey {
        content: content_of(chart, &input_for(chart)),
        frame_bits: (width_points.to_bits(), height_points.to_bits()),
        pixels: (
            (width_points * density).round().max(1.0) as u32,
            (height_points * density).round().max(1.0) as u32,
        ),
    }
}

/// Returns the kept surface for a key.
fn cached(key: &CacheKey) -> Option<cairo::ImageSurface> {
    CACHE.with(|cache| cache.borrow().iter().find(|(known, _)| known == key).map(|(_, surface)| surface.clone()))
}

/// Returns the newest kept surface of any size for the same content, to stretch while waiting.
fn cached_of_any_size(content: &str) -> Option<cairo::ImageSurface> {
    CACHE.with(|cache| {
        cache.borrow().iter().rev().find(|(known, _)| known.content == content).map(|(_, surface)| surface.clone())
    })
}

/// Returns the surface for a chart of the given size, making it when it is not already kept.
fn chart_surface(chart: &ChartObjectV1, width_points: f64, height_points: f64, density: f64) -> Option<cairo::ImageSurface> {
    let key = key_for(chart, width_points, height_points, density);
    if let Some(surface) = cached(&key) {
        return Some(surface);
    }
    let png = match render_line_chart_png(&input_for(chart), width_points, height_points, density) {
        Ok(png) => png,
        Err(error) => {
            log::warn!("A chart could not be drawn: {error}");
            return None;
        }
    };
    keep_png(key, &png)
}

/// Turns the PNG of a chart into a surface and keeps it under its key.
fn keep_png(key: CacheKey, png: &[u8]) -> Option<cairo::ImageSurface> {
    let decoded = image::load_from_memory(png).ok()?.to_rgba8();
    let decoded = DecodedImageV1 { width: decoded.width(), height: decoded.height(), rgba: decoded.into_raw() };
    let surface = decoded_image_to_cairo_surface(&decoded).ok()?;
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= CACHE_CAPACITY {
            cache.pop_front();
        }
        cache.push_back((key, surface.clone()));
    });
    Some(surface)
}

/// Asks for the exact image to be made after `delay`, replacing any earlier request and
/// restarting the wait.
fn schedule_settle(chart: &ChartObjectV1, width_points: f64, height_points: f64, density: f64, delay: Duration) {
    SETTLE.with(|settle| {
        let mut settle = settle.borrow_mut();
        settle.pending = Some(PendingChart { chart: chart.clone(), width_points, height_points, density });
        if let Some(timer) = settle.timer.take() {
            timer.destroy();
        }
        // The source goes on the context this thread runs, which in the application is the main one.
        let source = glib::timeout_source_new(delay, None, glib::Priority::DEFAULT, || {
            settle_now();
            glib::ControlFlow::Break
        });
        source.attach(Some(&glib::MainContext::ref_thread_default()));
        settle.timer = Some(source);
    });
}

/// Starts making the exact image that was asked for on a worker thread, and redraws the editor
/// when it is ready.
fn settle_now() {
    let pending = SETTLE.with(|settle| {
        let mut settle = settle.borrow_mut();
        // The timer has fired, so there is nothing left to remove.
        settle.timer = None;
        settle.pending.take()
    });
    let Some(pending) = pending else { return };
    let key = key_for(&pending.chart, pending.width_points, pending.height_points, pending.density);
    if cached(&key).is_some() {
        crate::ui::workspace::page_layout::editor::queue_active_page_editor_redraw();
        return;
    }
    let input = input_for(&pending.chart);
    let (width, height, density) = (pending.width_points, pending.height_points, pending.density);
    glib::spawn_future_local(async move {
        let made = gio::spawn_blocking(move || render_line_chart_png(&input, width, height, density)).await;
        match made {
            Ok(Ok(png)) => {
                if keep_png(key, &png).is_some() {
                    crate::ui::workspace::page_layout::editor::queue_active_page_editor_redraw();
                }
            }
            Ok(Err(error)) => log::warn!("A chart could not be drawn: {error}"),
            Err(_) => log::warn!("A chart could not be drawn: the worker stopped."),
        }
    });
}

/// Paints a surface stretched over the frame, clipped to it.
fn paint_surface(cr: &cairo::Context, surface: &cairo::ImageSurface, x: f64, y: f64, width: f64, height: f64) {
    let _ = cr.save();
    cr.rectangle(x, y, width, height);
    cr.clip();
    cr.translate(x, y);
    cr.scale(width / f64::from(surface.width()), height / f64::from(surface.height()));
    let pattern = cairo::SurfacePattern::create(surface);
    pattern.set_filter(cairo::Filter::Good);
    let _ = cr.set_source(&pattern);
    let _ = cr.paint();
    let _ = cr.restore();
}

/// Draws a chart in its frame. Does nothing when the chart cannot be drawn, such as for a frame
/// without size.
pub(crate) fn draw_chart(cr: &cairo::Context, bounds: &RectV1, chart: &ChartObjectV1, quality: ChartDrawQuality) {
    let (x, y) = (length_to_points(bounds.x), length_to_points(bounds.y));
    let (width, height) = (length_to_points(bounds.width), length_to_points(bounds.height));
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let density = pixels_per_point(cr);
    if let Some(placeholder) = placeholder_for(chart) {
        draw_placeholder(cr, x, y, width, height, placeholder, density);
        return;
    }
    let responsive = quality == ChartDrawQuality::Responsive && !is_document(cr);
    if responsive {
        let key = key_for(chart, width, height, density);
        if let Some(exact) = cached(&key) {
            paint_surface(cr, &exact, x, y, width, height);
            return;
        }
        if let Some(previous) = cached_of_any_size(&key.content) {
            paint_surface(cr, &previous, x, y, width, height);
            schedule_settle(chart, width, height, density, SETTLE_DELAY);
            return;
        }
        // The first time this chart is drawn there is nothing to stretch: show an empty frame and
        // make the image without holding up the canvas.
        let _ = cr.save();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(x, y, width, height);
        let _ = cr.fill();
        let _ = cr.restore();
        schedule_settle(chart, width, height, density, FIRST_DRAW_DELAY);
        return;
    }
    match chart_surface(chart, width, height, density) {
        Some(surface) => paint_surface(cr, &surface, x, y, width, height),
        None => draw_placeholder(cr, x, y, width, height, ChartPlaceholder::Failed, density),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LengthV1;

    /// A chart that has a type and one series, so it draws a chart and not a placeholder.
    fn drawable_chart() -> ChartObjectV1 {
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        chart.series = vec![crate::state::ChartSeriesV1 { id: "series-1".to_string(), ..Default::default() }];
        chart
    }

    fn frame(width: f64, height: f64) -> RectV1 {
        RectV1 { x: LengthV1::points(10.0), y: LengthV1::points(10.0), width: LengthV1::points(width), height: LengthV1::points(height) }
    }

    /// Forgets every kept image and any waiting request, so a test starts from nothing.
    fn clear_state() {
        CACHE.with(|cache| cache.borrow_mut().clear());
        SETTLE.with(|settle| {
            let mut settle = settle.borrow_mut();
            settle.pending = None;
            if let Some(timer) = settle.timer.take() {
                timer.destroy();
            }
        });
    }

    fn kept_images() -> usize {
        CACHE.with(|cache| cache.borrow().len())
    }

    fn waiting() -> bool {
        SETTLE.with(|settle| settle.borrow().pending.is_some())
    }

    fn draw_on_screen(width: f64, height: f64, quality: ChartDrawQuality) {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 600, 400).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_chart(&cr, &frame(width, height), &drawable_chart(), quality);
    }

    /// Runs the main loop of a private context until `done` is true or the time is up.
    fn run_until(context: &glib::MainContext, done: impl Fn() -> bool) {
        let deadline = std::time::Instant::now() + Duration::from_secs(60);
        while !done() && std::time::Instant::now() < deadline {
            context.iteration(false);
            std::thread::sleep(Duration::from_millis(5));
        }
    }

    #[test]
    fn resizing_on_the_canvas_stretches_the_last_image_and_makes_the_new_one_when_it_settles() {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                clear_state();
                // The first drawing has nothing to stretch: it shows an empty frame, and the image comes
                // from the worker.
                draw_on_screen(200.0, 120.0, ChartDrawQuality::Responsive);
                assert_eq!(kept_images(), 0, "the canvas is not held up");
                assert!(waiting());
                run_until(&context, || kept_images() == 1);
                assert_eq!((kept_images(), waiting()), (1, false));
                // Each new size during the drag makes nothing; it only waits.
                for width in [210.0, 230.0, 260.0, 300.0] {
                    draw_on_screen(width, 120.0, ChartDrawQuality::Responsive);
                    assert_eq!(kept_images(), 1, "nothing new is made while the size is changing");
                    assert!(waiting());
                }
                // When the size settles, only the final size is made.
                run_until(&context, || kept_images() == 2);
                assert_eq!((kept_images(), waiting()), (2, false));
                // Drawing that size again is exact and waits for nothing.
                draw_on_screen(300.0, 120.0, ChartDrawQuality::Responsive);
                assert_eq!((kept_images(), waiting()), (2, false));
            })
            .unwrap();
    }

    #[test]
    fn a_recording_surface_is_the_screen_as_gtk_draws_widgets_on_one() {
        let context = glib::MainContext::new();
        context
            .with_thread_default(|| {
                clear_state();
                let surface = cairo::RecordingSurface::create(cairo::Content::ColorAlpha, None).unwrap();
                let cr = cairo::Context::new(&surface).unwrap();
                assert!(!is_document(&cr));
                draw_chart(&cr, &frame(200.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
                assert_eq!(kept_images(), 0, "the first drawing does not hold the canvas up");
                run_until(&context, || kept_images() == 1);
                // Resizing makes nothing; the kept image is stretched.
                draw_chart(&cr, &frame(260.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
                assert_eq!(kept_images(), 1);
                assert!(waiting());
            })
            .unwrap();
    }

    #[test]
    fn a_document_never_stretches_a_chart() {
        clear_state();
        draw_on_screen(200.0, 120.0, ChartDrawQuality::Exact);
        let surface = cairo::PdfSurface::for_stream(400.0, 300.0, std::io::sink()).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_chart(&cr, &frame(300.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
        assert!(!waiting(), "a document makes its image at once");
        assert_eq!(kept_images(), 2);
    }

    #[test]
    fn exact_drawing_always_makes_the_image_for_the_size() {
        clear_state();
        draw_on_screen(200.0, 120.0, ChartDrawQuality::Exact);
        draw_on_screen(250.0, 120.0, ChartDrawQuality::Exact);
        assert_eq!((kept_images(), waiting()), (2, false));
    }

    fn painted_pixels(surface: &mut cairo::ImageSurface) -> usize {
        surface.flush();
        let data = surface.data().expect("surface data");
        data.chunks_exact(4).filter(|pixel| pixel[3] != 0).count()
    }

    #[test]
    fn a_chart_draws_inside_its_frame_only() {
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 300).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_chart(&cr, &frame(200.0, 100.0), &drawable_chart(), ChartDrawQuality::Exact);
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let painted_at = |x: usize, y: usize| data[y * stride + x * 4 + 3] != 0;
        // Inside the frame (10..210 by 10..110) the white chart background paints; outside it does not.
        assert!(painted_at(100, 60));
        assert!(!painted_at(300, 60) && !painted_at(100, 200) && !painted_at(5, 5));
    }

    #[test]
    fn a_chart_that_is_not_set_up_shows_what_to_do_next() {
        assert_eq!(placeholder_for(&ChartObjectV1::default()), Some(ChartPlaceholder::ChooseType));
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Pie));
        assert_eq!(placeholder_for(&chart), Some(ChartPlaceholder::AddSeries));
        assert_eq!(placeholder_for(&drawable_chart()), None);
        // The placeholder fills the frame at once, with nothing made in the background.
        clear_state();
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 300).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_chart(&cr, &frame(200.0, 100.0), &ChartObjectV1::default(), ChartDrawQuality::Responsive);
        }
        assert!(painted_pixels(&mut surface) > 0);
        assert_eq!((kept_images(), waiting()), (0, false));
    }

    #[test]
    fn a_frame_without_size_draws_nothing() {
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 100, 100).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_chart(&cr, &frame(0.0, 50.0), &drawable_chart(), ChartDrawQuality::Exact);
        }
        assert_eq!(painted_pixels(&mut surface), 0);
    }

    #[test]
    fn the_same_chart_is_made_once() {
        let chart = drawable_chart();
        clear_state();
        let first = chart_surface(&chart, 120.0, 80.0, 1.0).expect("draws");
        let second = chart_surface(&chart, 120.0, 80.0, 1.0).expect("draws");
        // A reused surface is the very same one.
        assert_eq!(first.to_raw_none(), second.to_raw_none());
        let other_size = chart_surface(&chart, 130.0, 80.0, 1.0).expect("draws");
        assert_ne!(first.to_raw_none(), other_size.to_raw_none());
    }

    /// Writes a one-page PDF with a chart for looking at, when `AKHSIA_CHART_PDF` names a file.
    #[test]
    fn writes_a_sample_pdf_for_inspection() {
        let Ok(path) = std::env::var("AKHSIA_CHART_PDF") else { return };
        let file = std::fs::File::create(path).unwrap();
        let surface = cairo::PdfSurface::for_stream(612.0, 400.0, file).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        cr.set_source_rgb(0.97, 0.97, 0.9);
        cr.paint().unwrap();
        draw_chart(&cr, &frame(360.0, 240.0), &drawable_chart(), ChartDrawQuality::Exact);
        surface.finish();
    }

    #[test]
    fn a_pdf_gets_a_print_resolution_chart() {
        let surface = cairo::PdfSurface::for_stream(200.0, 120.0, std::io::sink()).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        assert!((pixels_per_point(&cr) - PRINT_PIXELS_PER_POINT).abs() < f64::EPSILON);
        let screen = cairo::ImageSurface::create(cairo::Format::ARgb32, 10, 10).unwrap();
        let cr = cairo::Context::new(&screen).unwrap();
        cr.scale(2.0, 2.0);
        assert!((pixels_per_point(&cr) - 2.0).abs() < 1e-9);
    }
}
