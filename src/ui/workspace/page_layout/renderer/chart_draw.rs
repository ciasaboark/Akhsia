//! Draws chart widgets onto a cairo context.
//!
//! A chart is drawn as an image of the library's own making, at a resolution suited to where it is
//! going: the screen at its current zoom, or about 300 dpi for a PDF. Making the image costs more
//! than painting it, so the last few are kept and reused while nothing about the chart changes.

use std::cell::RefCell;
use std::collections::VecDeque;

use relm4::gtk::cairo;

use crate::chart_render::{LineChartInput, PRINT_PIXELS_PER_POINT, render_line_chart_png, sample_line_chart};
use crate::image_support::{DecodedImageV1, decoded_image_to_cairo_surface};
use crate::state::{ChartObjectV1, ChartTypeV1, RectV1, length_to_points};

/// How many chart images are kept for reuse.
const CACHE_CAPACITY: usize = 24;

/// The lowest resolution a chart is drawn at, in pixels per point, so a chart shown very small is
/// still legible when the view is zoomed in afterwards.
const MIN_PIXELS_PER_POINT: f64 = 1.0;

/// What identifies one drawn chart image.
#[derive(Clone, Debug, PartialEq, Eq)]
struct CacheKey {
    /// The chart's data and look, as text.
    content: String,
    /// The image's size in pixels.
    pixels: (u32, u32),
}

thread_local! {
    /// The charts drawn most recently on this thread, newest last.
    static CACHE: RefCell<VecDeque<(CacheKey, cairo::ImageSurface)>> = const { RefCell::new(VecDeque::new()) };
}

/// Returns how many pixels a point of the frame should have: print resolution for documents, the
/// current scale for the screen.
fn pixels_per_point(cr: &cairo::Context) -> f64 {
    let print = matches!(
        cr.target().type_(),
        cairo::SurfaceType::Pdf | cairo::SurfaceType::Ps | cairo::SurfaceType::Svg | cairo::SurfaceType::Recording
    );
    if print {
        return PRINT_PIXELS_PER_POINT;
    }
    let (dx, dy) = cr.user_to_device_distance(1.0, 0.0).unwrap_or((1.0, 0.0));
    dx.hypot(dy).clamp(MIN_PIXELS_PER_POINT, PRINT_PIXELS_PER_POINT)
}

/// Returns the data a chart is drawn from. A chart with no columns chosen shows sample data.
fn input_for(chart: &ChartObjectV1) -> LineChartInput {
    match chart.chart_type {
        ChartTypeV1::Line => sample_line_chart(),
    }
}

/// Returns the surface for a chart of the given size, making it when it is not already kept.
fn chart_surface(chart: &ChartObjectV1, width_points: f64, height_points: f64, density: f64) -> Option<cairo::ImageSurface> {
    let input = input_for(chart);
    let pixels = (
        (width_points * density).round().max(1.0) as u32,
        (height_points * density).round().max(1.0) as u32,
    );
    let key = CacheKey { content: format!("{:?}|{:?}|{}x{}", chart.chart_type, input, width_points, height_points), pixels };
    if let Some(surface) = CACHE.with(|cache| {
        cache.borrow().iter().find(|(known, _)| *known == key).map(|(_, surface)| surface.clone())
    }) {
        return Some(surface);
    }
    let png = match render_line_chart_png(&input, width_points, height_points, density) {
        Ok(png) => png,
        Err(error) => {
            log::warn!("A chart could not be drawn: {error}");
            return None;
        }
    };
    let decoded = image::load_from_memory(&png).ok()?.to_rgba8();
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

/// Draws a chart in its frame. Does nothing when the chart cannot be drawn, such as for a frame
/// without size.
pub(crate) fn draw_chart(cr: &cairo::Context, bounds: &RectV1, chart: &ChartObjectV1) {
    let (x, y) = (length_to_points(bounds.x), length_to_points(bounds.y));
    let (width, height) = (length_to_points(bounds.width), length_to_points(bounds.height));
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let Some(surface) = chart_surface(chart, width, height, pixels_per_point(cr)) else {
        return;
    };
    let _ = cr.save();
    cr.rectangle(x, y, width, height);
    cr.clip();
    cr.translate(x, y);
    cr.scale(width / f64::from(surface.width()), height / f64::from(surface.height()));
    let pattern = cairo::SurfacePattern::create(&surface);
    pattern.set_filter(cairo::Filter::Good);
    let _ = cr.set_source(&pattern);
    let _ = cr.paint();
    let _ = cr.restore();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::LengthV1;

    fn frame(width: f64, height: f64) -> RectV1 {
        RectV1 { x: LengthV1::points(10.0), y: LengthV1::points(10.0), width: LengthV1::points(width), height: LengthV1::points(height) }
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
            draw_chart(&cr, &frame(200.0, 100.0), &ChartObjectV1::default());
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
    fn a_frame_without_size_draws_nothing() {
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 100, 100).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            draw_chart(&cr, &frame(0.0, 50.0), &ChartObjectV1::default());
        }
        assert_eq!(painted_pixels(&mut surface), 0);
    }

    #[test]
    fn the_same_chart_is_made_once() {
        let chart = ChartObjectV1::default();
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
        draw_chart(&cr, &frame(360.0, 240.0), &ChartObjectV1::default());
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
