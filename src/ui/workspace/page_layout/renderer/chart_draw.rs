//! Draws chart widgets onto a cairo context.
//!
//! A chart is drawn as shapes, so it is as sharp as the text around it on a screen, in print and in a PDF. Laying it out
//! costs more than drawing it, so the shapes of the last few charts are kept and reused while nothing about them changes.
//! A chart of very many shapes is the exception: it is drawn once, at print resolution, and that picture is reused.
//!
//! On the editor's canvas a chart is also drawn *responsively*: while its frame is being resized
//! what was made for the previous size is stretched to the new one, and the exact chart is made on
//! a worker thread once the size has stopped changing for a moment, after which the canvas is
//! redrawn. A chart drawn for the first time shows an empty frame until it is ready. Documents
//! never stretch; they always get a chart made for their exact size, at once.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::{gio, glib};

use super::cairo_draw::{PageBitmapV1, bitmap_of};
use super::chart_placeholder::{ChartPlaceholder, draw_placeholder, draw_placeholder_with_detail};
use super::chart_shapes::{draw_chart_shapes, segments_in, unsupported_in};
use super::grid_viewer::bitmap_surface;
use crate::chart_render::{ChartInput, PRINT_PIXELS_PER_POINT, chart_shapes};
use crate::state::{ChartObjectV1, QueryResult, RectV1, length_to_points};

/// How many charts are kept for reuse.
const CACHE_CAPACITY: usize = 12;

/// How many charts' prepared data are kept.
const PREPARED_CAPACITY: usize = 8;

/// From how many segments on a chart on the screen is drawn from a picture. The canvas is redrawn at every move of the
/// mouse, and a chart can be on every page. An ordinary chart has a few hundred, and a line through every day of a year
/// about five thousand.
const SCREEN_PICTURE_SEGMENTS: usize = 6_000;

/// The most pixels such a picture may have along one side, so that a very large frame does not take too much memory.
const MAX_PICTURE_PX: f64 = 8192.0;

/// From how many segments on a chart is a picture in a document too, as it would make the file very large.
const DOCUMENT_PICTURE_SEGMENTS: usize = 50_000;

/// The lowest resolution a placeholder is drawn at, in pixels per point, so one shown very small is
/// still legible when the view is zoomed in afterwards.
const MIN_PIXELS_PER_POINT: f64 = 1.0;

/// How long the size of a chart must stay the same on the canvas before its exact chart is made.
const SETTLE_DELAY: Duration = Duration::from_millis(200);

/// How long to wait before making a chart that has never been drawn: none, since
/// nothing is changing.
const FIRST_DRAW_DELAY: Duration = Duration::ZERO;

/// How a chart is drawn when no chart of exactly the right size is kept.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ChartDrawQuality {
    /// Make the chart for exactly this size now. Used for documents and previews.
    Exact,
    /// Stretch the last one made if there is one, and make the exact chart once
    /// the size has settled. Used while the user is editing on the canvas.
    Responsive,
}

/// What identifies one kept chart.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheKey {
    /// The chart's data and look, as text.
    content: String,
    /// The frame's size in points, as the bits of the two numbers, since the chart is laid out for it.
    frame_bits: (u64, u64),
    /// Whether it was made for the screen, where a picture is used sooner.
    on_screen: bool,
}

/// A chart that is ready to be drawn, as a worker thread hands it over.
enum Made {
    Shapes(Arc<usvg::Tree>),
    Picture(PageBitmapV1),
}

/// A chart that is ready to be drawn.
#[derive(Clone, Debug)]
enum Drawing {
    Shapes(Arc<usvg::Tree>),
    Picture(cairo::ImageSurface),
}

/// What a chart draws, made from its series' data, with what identifies it.
struct Prepared {
    /// The lines and categories.
    input: ChartInput,
    /// Identifies the data and look, so a chart made from it can be found again.
    fingerprint: String,
}

/// A chart that is waiting for its size to settle.
struct PendingChart {
    prepared: Rc<Prepared>,
    width_points: f64,
    height_points: f64,
}

/// The timer that makes the exact chart once the frame has stopped changing.
#[derive(Default)]
struct Settle {
    /// The newest request; an older one is replaced, so only the final size is ever made.
    pending: Option<PendingChart>,
    /// The timer waiting to make it.
    timer: Option<glib::Source>,
}

thread_local! {
    /// The charts drawn most recently on this thread, newest last.
    static CACHE: RefCell<VecDeque<(CacheKey, Drawing)>> = const { RefCell::new(VecDeque::new()) };
    /// The chart waiting for its size to settle.
    static SETTLE: RefCell<Settle> = RefCell::new(Settle::default());
    /// The data of the charts drawn most recently, so reading a result is done once, not on every
    /// redraw. Newest last.
    static PREPARED: RefCell<VecDeque<(String, Rc<Prepared>)>> = const { RefCell::new(VecDeque::new()) };
}

/// Returns how many pixels a point of a placeholder should have: print resolution for documents, the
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

/// Returns a short description of a result that changes when the result does: where it is, how big
/// it is, and its first and last rows.
fn result_signature(result: &QueryResult) -> String {
    let row = |row: Option<&crate::state::ResultRow>| {
        row.map(|row| row.values.iter().map(|cell| cell.text.as_deref().unwrap_or("\u{0}")).collect::<Vec<_>>().join("\u{1f}"))
    };
    format!(
        "{:p}:{}:{}:{:?}:{:?}",
        result as *const QueryResult,
        result.rows.len(),
        result.columns.len(),
        row(result.rows.first()),
        row(result.rows.last())
    )
}

/// Reads what a chart draws from its series' queries, or `None` when there is nothing to draw. The
/// data is kept, so it is read again only when the series or the results change.
fn prepare<'a>(chart: &ChartObjectV1, results: &dyn Fn(&str) -> Option<&'a QueryResult>) -> Option<Rc<Prepared>> {
    let mut key = format!("{:?}|{:?}|{:?}|{:?}", chart.chart_type, chart.series, chart.style, chart.background_color);
    // "This week" is a different set of rows tomorrow, so a chart with such rules is read again when the day changes.
    if chart.series.iter().any(|series| series.filters.iter().any(|filter| filter.has_rules())) {
        key.push_str(&chrono::Local::now().date_naive().to_string());
    }
    for series in &chart.series {
        match results(&series.query_key()) {
            Some(result) => key.push_str(&result_signature(result)),
            None => key.push('-'),
        }
    }
    if let Some(found) = PREPARED.with(|cache| cache.borrow().iter().find(|(known, _)| *known == key).map(|(_, prepared)| prepared.clone())) {
        return Some(found);
    }
    let input = crate::chart_data::chart_input(chart, results)?;
    let fingerprint = blake3::hash(format!("{:?}", input).as_bytes()).to_hex().to_string();
    let prepared = Rc::new(Prepared { input, fingerprint });
    PREPARED.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= PREPARED_CAPACITY {
            cache.pop_front();
        }
        cache.push_back((key, prepared.clone()));
    });
    Some(prepared)
}

/// Returns the key of a chart of the given size.
fn key_for(prepared: &Prepared, width_points: f64, height_points: f64, on_screen: bool) -> CacheKey {
    CacheKey { content: prepared.fingerprint.clone(), frame_bits: (width_points.to_bits(), height_points.to_bits()), on_screen }
}

/// Returns the kept chart for a key.
fn cached(key: &CacheKey) -> Option<Drawing> {
    CACHE.with(|cache| cache.borrow().iter().find(|(known, _)| known == key).map(|(_, drawing)| drawing.clone()))
}

/// Returns the newest kept chart of any size for the same content, to stretch while waiting.
fn cached_of_any_size(content: &str) -> Option<Drawing> {
    CACHE.with(|cache| {
        let cache = cache.borrow();
        cache.iter().rev().find(|(known, _)| known.content == content && known.on_screen).map(|(_, drawing)| drawing.clone())
    })
}

/// Makes a chart of the given size, or `None` when it cannot be drawn. This can run on any thread.
fn make(input: &ChartInput, width_points: f64, height_points: f64, on_screen: bool) -> Option<Made> {
    let shapes = chart_shapes(input, width_points, height_points).inspect_err(|error| log::warn!("A chart could not be drawn: {error}")).ok()?;
    if let Some(what) = unsupported_in(shapes.root()) {
        log::warn!("A chart is drawn without {what}.");
    }
    if segments_in(shapes.root()) < if on_screen { SCREEN_PICTURE_SEGMENTS } else { DOCUMENT_PICTURE_SEGMENTS } {
        return Some(Made::Shapes(Arc::new(shapes)));
    }
    let side = |points: f64| (points * PRINT_PIXELS_PER_POINT).round().clamp(1.0, MAX_PICTURE_PX);
    let (width, height) = (side(width_points), side(height_points));
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, width as i32, height as i32).ok()?;
    {
        let cr = cairo::Context::new(&surface).ok()?;
        draw_chart_shapes(&cr, &shapes, (0.0, 0.0, width, height));
    }
    bitmap_of(surface, false).ok().map(Made::Picture)
}

/// Returns the chart of the given size, making it when it is not already kept.
fn drawing_for(prepared: &Prepared, width_points: f64, height_points: f64, on_screen: bool) -> Option<Drawing> {
    let key = key_for(prepared, width_points, height_points, on_screen);
    cached(&key).or_else(|| keep(key, make(&prepared.input, width_points, height_points, on_screen)?))
}

/// Keeps a chart under its key.
fn keep(key: CacheKey, made: Made) -> Option<Drawing> {
    let drawing = match made {
        Made::Shapes(shapes) => Drawing::Shapes(shapes),
        Made::Picture(bitmap) => Drawing::Picture(bitmap_surface(bitmap)?),
    };
    CACHE.with(|cache| {
        let mut cache = cache.borrow_mut();
        if cache.len() >= CACHE_CAPACITY {
            cache.pop_front();
        }
        cache.push_back((key, drawing.clone()));
    });
    Some(drawing)
}

/// Draws a chart over its frame, clipped to it. One that was made for another size is stretched.
fn paint(cr: &cairo::Context, drawing: &Drawing, (x, y, width, height): (f64, f64, f64, f64)) {
    let surface = match drawing {
        Drawing::Shapes(shapes) => return draw_chart_shapes(cr, shapes, (x, y, width, height)),
        Drawing::Picture(surface) => surface,
    };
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

/// Asks for the exact chart to be made after `delay`, replacing any earlier request and
/// restarting the wait.
fn schedule_settle(prepared: &Rc<Prepared>, width_points: f64, height_points: f64, delay: Duration) {
    SETTLE.with(|settle| {
        let mut settle = settle.borrow_mut();
        settle.pending = Some(PendingChart { prepared: prepared.clone(), width_points, height_points });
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

/// Starts making the exact chart that was asked for on a worker thread, and redraws the editor
/// when it is ready.
fn settle_now() {
    let pending = SETTLE.with(|settle| {
        let mut settle = settle.borrow_mut();
        // The timer has fired, so there is nothing left to remove.
        settle.timer = None;
        settle.pending.take()
    });
    let Some(pending) = pending else { return };
    let key = key_for(&pending.prepared, pending.width_points, pending.height_points, true);
    if cached(&key).is_some() {
        crate::ui::workspace::page_layout::editor::queue_active_page_editor_redraw();
        return;
    }
    let input = pending.prepared.input.clone();
    let (width, height) = (pending.width_points, pending.height_points);
    glib::spawn_future_local(async move {
        let made = gio::spawn_blocking(move || make(&input, width, height, true)).await;
        match made {
            Ok(Some(chart)) => {
                keep(key, chart);
                crate::ui::workspace::page_layout::editor::queue_active_page_editor_redraw();
            }
            Ok(None) => {}
            Err(_) => log::warn!("A chart could not be drawn: the worker stopped."),
        }
    });
}

/// Draws a chart in its frame. Does nothing when the chart cannot be drawn, such as for a frame
/// without size.
pub(crate) fn draw_chart<'a>(
    cr: &cairo::Context,
    bounds: &RectV1,
    chart: &ChartObjectV1,
    quality: ChartDrawQuality,
    results: &dyn Fn(&str) -> Option<&'a QueryResult>,
) {
    draw_chart_content(cr, bounds, chart, quality, results);
    // The border is not kept with the chart, so changing it costs a stroke, not a new chart.
    if let Some(border) = &chart.border {
        stroke_border(cr, bounds, border);
    }
}

/// Strokes a line just inside the frame.
fn stroke_border(cr: &cairo::Context, bounds: &RectV1, border: &crate::state::StrokeV1) {
    let (x, y) = (length_to_points(bounds.x), length_to_points(bounds.y));
    let (width, height) = (length_to_points(bounds.width), length_to_points(bounds.height));
    let line = length_to_points(border.width);
    let Ok(color) = gtk::gdk::RGBA::parse(&border.color) else {
        return;
    };
    if line <= 0.0 || width <= line || height <= line {
        return;
    }
    let _ = cr.save();
    cr.set_source_rgba(f64::from(color.red()), f64::from(color.green()), f64::from(color.blue()), f64::from(color.alpha()));
    cr.set_line_width(line);
    cr.rectangle(x + line / 2.0, y + line / 2.0, width - line, height - line);
    let _ = cr.stroke();
    let _ = cr.restore();
}

/// Draws what is inside a chart's frame: the chart, or a placeholder.
fn draw_chart_content<'a>(
    cr: &cairo::Context,
    bounds: &RectV1,
    chart: &ChartObjectV1,
    quality: ChartDrawQuality,
    results: &dyn Fn(&str) -> Option<&'a QueryResult>,
) {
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
    let Some(prepared) = prepare(chart, results) else {
        draw_placeholder(cr, x, y, width, height, ChartPlaceholder::NoData, density);
        return;
    };
    let responsive = quality == ChartDrawQuality::Responsive && !is_document(cr);
    if responsive {
        let key = key_for(&prepared, width, height, true);
        if let Some(exact) = cached(&key) {
            paint(cr, &exact, (x, y, width, height));
            return;
        }
        if let Some(previous) = cached_of_any_size(&key.content) {
            paint(cr, &previous, (x, y, width, height));
            schedule_settle(&prepared, width, height, SETTLE_DELAY);
            return;
        }
        // The first time this chart is drawn there is nothing to stretch: show an empty frame and
        // make the chart without holding up the canvas.
        let _ = cr.save();
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(x, y, width, height);
        let _ = cr.fill();
        let _ = cr.restore();
        schedule_settle(&prepared, width, height, FIRST_DRAW_DELAY);
        return;
    }
    match drawing_for(&prepared, width, height, !is_document(cr)) {
        Some(drawing) => paint(cr, &drawing, (x, y, width, height)),
        None => draw_placeholder(cr, x, y, width, height, ChartPlaceholder::Failed, density),
    }
}

/// Draws a chart on the page editor's canvas. It is the one place that says what is wrong when a
/// chart has nothing to draw, as the person editing can fix it; a page that is viewed, printed or
/// saved shows the generic placeholder and no more.
pub(crate) fn draw_chart_for_editor(cr: &cairo::Context, bounds: &RectV1, chart: &ChartObjectV1, quality: ChartDrawQuality) {
    let queries = crate::ui::workspace::page_layout::common::layout_adapter::available_queries();
    let lookup = |key: &str| queries.iter().find(|query| query.uuid.to_string() == key).and_then(|query| query.result.as_deref());
    if placeholder_for(chart).is_none() && prepare(chart, &lookup).is_none() {
        let problems = crate::chart_data::chart_problems(chart, &lookup);
        if !problems.is_empty() {
            let (x, y) = (length_to_points(bounds.x), length_to_points(bounds.y));
            let (width, height) = (length_to_points(bounds.width), length_to_points(bounds.height));
            let detail = problems.iter().take(2).cloned().collect::<Vec<_>>().join("\n");
            draw_placeholder_with_detail(cr, x, y, width, height, ChartPlaceholder::NoData, pixels_per_point(cr), Some(&detail));
            return;
        }
    }
    draw_chart(cr, bounds, chart, quality, &lookup);
}

/// Draws a chart in a preview, reading the series' data from the report's queries as they are now.
pub(crate) fn draw_chart_from_report_queries(cr: &cairo::Context, bounds: &RectV1, chart: &ChartObjectV1, quality: ChartDrawQuality) {
    let queries = crate::ui::workspace::page_layout::common::layout_adapter::available_queries();
    let lookup = |key: &str| {
        queries.iter().find(|query| query.uuid.to_string() == key).and_then(|query| query.result.as_deref())
    };
    draw_chart(cr, bounds, chart, quality, &lookup);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LengthV1;

    use crate::formatting::DataKind;
    use crate::state::{ChartSeriesV1, ChartTypeV1, QueryColumnSourceV1, ResultCell, ResultColumn, ResultRow, ROLE_CATEGORIES, ROLE_VALUES};

    const QUERY: &str = "6f9619ff-8b86-d011-b42d-00cf4fc964ff";

    /// A result with a month and a number for it.
    fn sample_result() -> QueryResult {
        QueryResult {
            columns: vec![
                ResultColumn { name: "Month".to_string(), source: None, kind: DataKind::Text },
                ResultColumn { name: "Sales".to_string(), source: None, kind: DataKind::Number },
            ],
            rows: ["Jan", "Feb", "Mar", "Apr"]
                .iter()
                .zip([10, 14, 9, 17])
                .map(|(month, sales)| ResultRow { values: vec![ResultCell::value(month.to_string()), ResultCell::value(sales.to_string())] })
                .collect(),
            row_count: 4,
        }
    }

    /// A chart that has a type and one series that reads the sample result, so it draws a chart and
    /// not a placeholder.
    fn drawable_chart() -> ChartObjectV1 {
        let field = |name: &str| QueryColumnSourceV1::Field { source_id: None, name: name.to_string() };
        let mut series = ChartSeriesV1 { id: "series-1".to_string(), query_id: QUERY.to_string(), color: Some("#4c78a8".to_string()), ..Default::default() };
        series.set_column(ROLE_CATEGORIES, Some(field("Month")));
        series.set_column(ROLE_VALUES, Some(field("Sales")));
        let mut chart = ChartObjectV1::default();
        chart.set_chart_type(Some(ChartTypeV1::Line));
        chart.series = vec![series];
        chart
    }

    /// Draws a chart reading the sample result.
    fn draw_test(cr: &cairo::Context, bounds: &RectV1, chart: &ChartObjectV1, quality: ChartDrawQuality) {
        let data = sample_result();
        draw_chart(cr, bounds, chart, quality, &|key| (key == QUERY).then_some(&data));
    }

    fn frame(width: f64, height: f64) -> RectV1 {
        RectV1 { x: LengthV1::points(10.0), y: LengthV1::points(10.0), width: LengthV1::points(width), height: LengthV1::points(height) }
    }

    /// Forgets every kept chart and any waiting request, so a test starts from nothing.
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

    fn kept_charts() -> usize {
        CACHE.with(|cache| cache.borrow().len())
    }

    fn waiting() -> bool {
        SETTLE.with(|settle| settle.borrow().pending.is_some())
    }

    fn draw_on_screen(width: f64, height: f64, quality: ChartDrawQuality) {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 600, 400).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_test(&cr, &frame(width, height), &drawable_chart(), quality);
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
                assert_eq!(kept_charts(), 0, "the canvas is not held up");
                assert!(waiting());
                run_until(&context, || kept_charts() == 1);
                assert_eq!((kept_charts(), waiting()), (1, false));
                // Each new size during the drag makes nothing; it only waits.
                for width in [210.0, 230.0, 260.0, 300.0] {
                    draw_on_screen(width, 120.0, ChartDrawQuality::Responsive);
                    assert_eq!(kept_charts(), 1, "nothing new is made while the size is changing");
                    assert!(waiting());
                }
                // When the size settles, only the final size is made.
                run_until(&context, || kept_charts() == 2);
                assert_eq!((kept_charts(), waiting()), (2, false));
                // Drawing that size again is exact and waits for nothing.
                draw_on_screen(300.0, 120.0, ChartDrawQuality::Responsive);
                assert_eq!((kept_charts(), waiting()), (2, false));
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
                draw_test(&cr, &frame(200.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
                assert_eq!(kept_charts(), 0, "the first drawing does not hold the canvas up");
                run_until(&context, || kept_charts() == 1);
                // Resizing makes nothing; the kept image is stretched.
                draw_test(&cr, &frame(260.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
                assert_eq!(kept_charts(), 1);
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
        draw_test(&cr, &frame(300.0, 120.0), &drawable_chart(), ChartDrawQuality::Responsive);
        assert!(!waiting(), "a document makes its image at once");
        assert_eq!(kept_charts(), 2);
    }

    #[test]
    fn exact_drawing_always_makes_the_image_for_the_size() {
        clear_state();
        draw_on_screen(200.0, 120.0, ChartDrawQuality::Exact);
        draw_on_screen(250.0, 120.0, ChartDrawQuality::Exact);
        assert_eq!((kept_charts(), waiting()), (2, false));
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
            draw_test(&cr, &frame(200.0, 100.0), &drawable_chart(), ChartDrawQuality::Exact);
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
            draw_test(&cr, &frame(200.0, 100.0), &ChartObjectV1::default(), ChartDrawQuality::Responsive);
        }
        assert!(painted_pixels(&mut surface) > 0);
        assert_eq!((kept_charts(), waiting()), (0, false));
    }

    #[test]
    fn a_chart_draws_the_data_of_its_series_and_a_series_without_data_shows_a_placeholder() {
        let data = sample_result();
        let chart = drawable_chart();
        let prepared = prepare(&chart, &|key| (key == QUERY).then_some(&data)).expect("the series has data");
        let ChartInput::Axis(input) = &prepared.input else { panic!("a line chart prepares a line") };
        assert_eq!(input.categories, ["Jan", "Feb", "Mar", "Apr"]);
        assert_eq!(input.series.len(), 1);
        assert_eq!(input.series[0].values, [Some(10.0), Some(14.0), Some(9.0), Some(17.0)]);
        assert!(prepare(&chart, &|_| None).is_none(), "a series whose query has no result draws nothing");
        // The same chart on the same data is prepared once.
        let again = prepare(&chart, &|key| (key == QUERY).then_some(&data)).unwrap();
        assert!(Rc::ptr_eq(&prepared, &again));
        // With no result the frame is filled with the placeholder at once and nothing is made.
        clear_state();
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 300).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_chart(&cr, &frame(200.0, 100.0), &chart, ChartDrawQuality::Responsive, &|_| None);
        }
        assert!(painted_pixels(&mut surface) > 0);
        assert_eq!((kept_charts(), waiting()), (0, false));
    }

    #[test]
    fn a_border_is_drawn_just_inside_the_frame_and_is_not_part_of_the_image() {
        let mut chart = drawable_chart();
        chart.border = Some(crate::state::StrokeV1 {
            color: "#ff0000".to_string(),
            width: crate::state::LengthV1::points(4.0),
            ..Default::default()
        });
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 400, 300).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            // A chart that is not set up shows its placeholder, and still has its border.
            draw_test(&cr, &frame(200.0, 100.0), &ChartObjectV1 { border: chart.border.clone(), ..Default::default() }, ChartDrawQuality::Exact);
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let at = |x: usize, y: usize| [data[y * stride + x * 4 + 2], data[y * stride + x * 4 + 1], data[y * stride + x * 4]];
        assert_eq!(at(100, 11), [255, 0, 0], "the top edge of the frame (10 to 14 across) is red");
        assert_ne!(at(100, 40), [255, 0, 0], "inside the frame it is not");
        drop(data);
        // The border is not in the cache key: the same chart with and without one is one image.
        clear_state();
        let data = sample_result();
        let lookup = |key: &str| (key == QUERY).then_some(&data);
        let without = prepare(&drawable_chart(), &lookup).unwrap();
        let with = prepare(&chart, &lookup).unwrap();
        assert_eq!(without.fingerprint, with.fingerprint);
    }

    #[test]
    fn a_frame_without_size_draws_nothing() {
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 100, 100).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_test(&cr, &frame(0.0, 50.0), &drawable_chart(), ChartDrawQuality::Exact);
        }
        assert_eq!(painted_pixels(&mut surface), 0);
    }

    #[test]
    fn the_same_chart_is_made_once() {
        let chart = drawable_chart();
        clear_state();
        let data = sample_result();
        let prepared = prepare(&chart, &|key| (key == QUERY).then_some(&data)).expect("there is data to draw");
        let shapes = |width: f64| match drawing_for(&prepared, width, 80.0, true) {
            Some(Drawing::Shapes(shapes)) => shapes,
            other => panic!("an ordinary chart is shapes, not {other:?}"),
        };
        let first = shapes(120.0);
        assert!(Arc::ptr_eq(&first, &shapes(120.0)), "the kept chart is used again");
        assert!(!Arc::ptr_eq(&first, &shapes(130.0)));
    }

    #[test]
    fn a_chart_of_very_many_shapes_is_a_picture_on_the_screen_first_and_then_everywhere() {
        let line = |points: usize| {
            let mut input = crate::chart_render::sample_axis_chart();
            input.categories = (0..points).map(|index| index.to_string()).collect();
            for series in &mut input.series {
                series.values = (0..points).map(|index| Some((index * 7919 % 1009) as f64)).collect();
            }
            ChartInput::Axis(input)
        };
        let is_picture = |points: usize, on_screen: bool| match make(&line(points), 200.0, 120.0, on_screen).expect("draws") {
            Made::Shapes(_) => false,
            Made::Picture(picture) => {
                assert_eq!((picture.width, picture.height), (833, 500), "at print resolution");
                true
            }
        };
        assert_eq!((is_picture(12, true), is_picture(12, false)), (false, false));
        assert_eq!((is_picture(600, true), is_picture(600, false)), (true, false));
        assert!(is_picture(5000, false));
    }

    #[test]
    fn a_pdf_gets_a_chart_as_shapes_and_not_as_a_picture() {
        clear_state();
        let surface = cairo::PdfSurface::for_stream(400.0, 300.0, Vec::<u8>::new()).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_test(&cr, &frame(300.0, 200.0), &drawable_chart(), ChartDrawQuality::Exact);
        }
        let bytes = surface.finish_output_stream().unwrap().downcast::<Vec<u8>>().unwrap();
        assert!(!bytes.windows(6).any(|part| part == b"/Image"), "there is no picture in the PDF");
        assert!(bytes.len() > 2000, "there is a chart in it: {} bytes", bytes.len());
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
        draw_test(&cr, &frame(360.0, 240.0), &drawable_chart(), ChartDrawQuality::Exact);
        surface.finish();
    }

    #[test]
    fn a_pdf_gets_a_print_resolution_placeholder() {
        let surface = cairo::PdfSurface::for_stream(200.0, 120.0, std::io::sink()).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        assert!((pixels_per_point(&cr) - PRINT_PIXELS_PER_POINT).abs() < f64::EPSILON);
        let screen = cairo::ImageSurface::create(cairo::Format::ARgb32, 10, 10).unwrap();
        let cr = cairo::Context::new(&screen).unwrap();
        cr.scale(2.0, 2.0);
        assert!((pixels_per_point(&cr) - 2.0).abs() < 1e-9);
    }
}
