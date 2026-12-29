//! Draws the shapes that a chart is made of onto a cairo context.
//!
//! A chart stays shapes all the way to the page: a screen gets it at exactly its own pixels, and a PDF gets shapes that
//! are sharp at any size. Its text has been turned into outlines, so it looks the same on every system.

use relm4::gtk::cairo;
use usvg::tiny_skia_path::{LineCap, LineJoin, PathSegment, Point, Transform};

/// How many segments of a long line are drawn at a time.
const PIECE_SEGMENTS: usize = 64;

/// Draws a chart over the frame at `x` and `y`, clipped to it.
pub(super) fn draw_chart_shapes(cr: &cairo::Context, tree: &usvg::Tree, (x, y, width, height): (f64, f64, f64, f64)) {
    let size = tree.size();
    let _ = cr.save();
    cr.rectangle(x, y, width, height);
    cr.clip();
    cr.translate(x, y);
    cr.scale(width / f64::from(size.width()), height / f64::from(size.height()));
    draw_group(cr, tree.root());
    let _ = cr.restore();
}

/// Counts the segments of a chart's shapes without its text: how much work it is to draw.
pub(super) fn segments_in(group: &usvg::Group) -> usize {
    let segments = |node: &usvg::Node| match node {
        usvg::Node::Group(group) => segments_in(group),
        usvg::Node::Path(path) => path.data().len(),
        usvg::Node::Text(_) | usvg::Node::Image(_) => 0,
    };
    group.children().iter().map(segments).sum()
}

/// Says what of a chart cannot be drawn as shapes, for the log. The chart library uses none of it at this time.
pub(super) fn unsupported_in(group: &usvg::Group) -> Option<&'static str> {
    if group.clip_path().is_some() || group.mask().is_some() || !group.filters().is_empty() || group.blend_mode() != usvg::BlendMode::Normal {
        return Some("a clip, mask, filter or blend mode");
    }
    let odd = |paint: &usvg::Paint| matches!(paint, usvg::Paint::RadialGradient(_) | usvg::Paint::Pattern(_));
    group.children().iter().find_map(|node| match node {
        usvg::Node::Group(group) => unsupported_in(group),
        usvg::Node::Text(text) => unsupported_in(text.flattened()),
        usvg::Node::Image(_) => Some("a picture"),
        usvg::Node::Path(path) => {
            let paints = [path.fill().map(usvg::Fill::paint), path.stroke().map(usvg::Stroke::paint)];
            paints.into_iter().flatten().any(odd).then_some("a radial gradient or a pattern")
        }
    })
}

fn matrix_of(transform: Transform) -> cairo::Matrix {
    let [xx, yx, xy, yy, x0, y0] = [transform.sx, transform.ky, transform.kx, transform.sy, transform.tx, transform.ty].map(f64::from);
    cairo::Matrix::new(xx, yx, xy, yy, x0, y0)
}

fn draw_group(cr: &cairo::Context, group: &usvg::Group) {
    let _ = cr.save();
    if !group.transform().is_identity() {
        cr.transform(matrix_of(group.transform()));
    }
    // What is see-through as a whole is put together first, so that its parts do not show through each other.
    let opacity = group.opacity().get();
    if opacity < 1.0 {
        cr.push_group();
    }
    for node in group.children() {
        match node {
            usvg::Node::Group(group) => draw_group(cr, group),
            usvg::Node::Path(path) => draw_path(cr, path),
            usvg::Node::Text(text) => draw_group(cr, text.flattened()),
            usvg::Node::Image(_) => {}
        }
    }
    if opacity < 1.0 && cr.pop_group_to_source().is_ok() {
        let _ = cr.paint_with_alpha(f64::from(opacity));
    }
    let _ = cr.restore();
}

fn draw_path(cr: &cairo::Context, path: &usvg::Path) {
    if !path.is_visible() {
        return;
    }
    let smooth = path.rendering_mode().use_shape_antialiasing();
    cr.set_antialias(if smooth { cairo::Antialias::Default } else { cairo::Antialias::None });
    if let Some(stroke) = path.stroke().filter(|_| path.fill().is_none())
        && stroke.opacity().get() >= 1.0
        && stroke.dasharray().is_none()
        && path.data().len() > PIECE_SEGMENTS * 2
    {
        stroke_in_pieces(cr, path, stroke);
        return;
    }
    let mut at = (0.0, 0.0);
    for segment in path.data().segments() {
        add_segment(cr, segment, &mut at);
    }
    let stroke_first = path.paint_order() == usvg::PaintOrder::StrokeAndFill;
    if stroke_first {
        stroke_path(cr, path);
    }
    if let Some(fill) = path.fill()
        && set_paint(cr, fill.paint(), fill.opacity())
    {
        cr.set_fill_rule(match fill.rule() {
            usvg::FillRule::NonZero => cairo::FillRule::Winding,
            usvg::FillRule::EvenOdd => cairo::FillRule::EvenOdd,
        });
        let _ = cr.fill_preserve();
    }
    if !stroke_first {
        stroke_path(cr, path);
    }
    cr.new_path();
}

/// Adds one segment to the path of the context. `at` is where the one before it ended.
fn add_segment(cr: &cairo::Context, segment: PathSegment, at: &mut (f64, f64)) {
    let pair = |point: Point| (f64::from(point.x), f64::from(point.y));
    match segment {
        PathSegment::MoveTo(to) => {
            *at = pair(to);
            cr.move_to(at.0, at.1);
        }
        PathSegment::LineTo(to) => {
            *at = pair(to);
            cr.line_to(at.0, at.1);
        }
        // Cairo only has curves with two control points.
        PathSegment::QuadTo(control, to) => {
            let (control, to) = (pair(control), pair(to));
            let toward = |from: f64, control: f64| from + (control - from) * 2.0 / 3.0;
            cr.curve_to(toward(at.0, control.0), toward(at.1, control.1), toward(to.0, control.0), toward(to.1, control.1), to.0, to.1);
            *at = to;
        }
        PathSegment::CubicTo(first, second, to) => {
            let (first, second) = (pair(first), pair(second));
            *at = pair(to);
            cr.curve_to(first.0, first.1, second.0, second.1, at.0, at.1);
        }
        PathSegment::Close => cr.close_path(),
    }
}

/// Strokes a line of very many segments a piece at a time. The work for one stroke grows much faster than the number of
/// its segments, and the pieces of a solid line look the same as the whole.
fn stroke_in_pieces(cr: &cairo::Context, path: &usvg::Path, stroke: &usvg::Stroke) {
    if !set_stroke(cr, stroke) {
        return;
    }
    // A piece ends where the next one starts, and round ends leave no notch there.
    cr.set_line_cap(cairo::LineCap::Round);
    cr.new_path();
    let mut at = (0.0, 0.0);
    for (index, segment) in path.data().segments().enumerate() {
        add_segment(cr, segment, &mut at);
        if index % PIECE_SEGMENTS == PIECE_SEGMENTS - 1 && !matches!(segment, PathSegment::Close) {
            let _ = cr.stroke();
            cr.move_to(at.0, at.1);
        }
    }
    let _ = cr.stroke();
}

fn stroke_path(cr: &cairo::Context, path: &usvg::Path) {
    if let Some(stroke) = path.stroke()
        && set_stroke(cr, stroke)
    {
        let _ = cr.stroke_preserve();
    }
}

/// Sets how a line is drawn. Returns false for one that cannot be drawn.
fn set_stroke(cr: &cairo::Context, stroke: &usvg::Stroke) -> bool {
    if !set_paint(cr, stroke.paint(), stroke.opacity()) {
        return false;
    }
    let style = stroke.to_tiny_skia();
    cr.set_line_width(f64::from(style.width));
    cr.set_miter_limit(f64::from(style.miter_limit));
    cr.set_line_cap(match style.line_cap {
        LineCap::Butt => cairo::LineCap::Butt,
        LineCap::Round => cairo::LineCap::Round,
        LineCap::Square => cairo::LineCap::Square,
    });
    cr.set_line_join(match style.line_join {
        LineJoin::Miter | LineJoin::MiterClip => cairo::LineJoin::Miter,
        LineJoin::Round => cairo::LineJoin::Round,
        LineJoin::Bevel => cairo::LineJoin::Bevel,
    });
    let dashes: Vec<f64> = stroke.dasharray().unwrap_or_default().iter().copied().map(f64::from).collect();
    cr.set_dash(&dashes, f64::from(stroke.dashoffset()));
    true
}

/// Sets what a shape is painted with. Returns false for what cannot be drawn.
fn set_paint(cr: &cairo::Context, paint: &usvg::Paint, opacity: usvg::Opacity) -> bool {
    let part = |value: u8| f64::from(value) / 255.0;
    let opacity = f64::from(opacity.get());
    match paint {
        usvg::Paint::Color(color) => cr.set_source_rgba(part(color.red), part(color.green), part(color.blue), opacity),
        usvg::Paint::LinearGradient(gradient) => {
            let [x1, y1, x2, y2] = [gradient.x1(), gradient.y1(), gradient.x2(), gradient.y2()].map(f64::from);
            let pattern = cairo::LinearGradient::new(x1, y1, x2, y2);
            for stop in gradient.stops() {
                let color = stop.color();
                let alpha = f64::from(stop.opacity().get()) * opacity;
                pattern.add_color_stop_rgba(f64::from(stop.offset().get()), part(color.red), part(color.green), part(color.blue), alpha);
            }
            pattern.set_extend(match gradient.spread_method() {
                usvg::SpreadMethod::Pad => cairo::Extend::Pad,
                usvg::SpreadMethod::Reflect => cairo::Extend::Reflect,
                usvg::SpreadMethod::Repeat => cairo::Extend::Repeat,
            });
            // A pattern's matrix leads from the page to the pattern, the other way round than a transform.
            let Ok(matrix) = matrix_of(gradient.transform()).try_invert() else { return false };
            pattern.set_matrix(matrix);
            let _ = cr.set_source(&pattern);
        }
        usvg::Paint::RadialGradient(_) | usvg::Paint::Pattern(_) => return false,
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chart_render::*;
    
    fn all_charts() -> Vec<(&'static str, ChartInput)> {
        let axis = |kind| { let mut input = sample_axis_chart(); input.kind = kind; ChartInput::Axis(input) };
        vec![
            ("line", axis(AxisKind::Line)), ("bar", axis(AxisKind::Bar)), ("horizontal-bar", axis(AxisKind::HorizontalBar)), ("radar", axis(AxisKind::Radar)),
            ("histogram", ChartInput::Axis(sample_histogram_chart())), ("waterfall", ChartInput::Axis(sample_waterfall_chart())),
            ("scatter", ChartInput::Scatter(sample_scatter_chart())), ("gauge", ChartInput::Gauge(sample_gauge_chart())),
            ("treemap", ChartInput::Pie(sample_treemap_chart())), ("funnel", ChartInput::Pie(sample_funnel_chart())), ("heatmap", ChartInput::Heatmap(sample_heatmap_chart())),
            ("pie", { let mut p = sample_treemap_chart(); p.kind = RoundKind::Pie; ChartInput::Pie(p) }),
        ]
    }

    /// Draws on white at one pixel for each point, and returns the pixels.
    fn drawn(draw: impl Fn(&cairo::Context)) -> Vec<u8> {
        let mut surface = cairo::ImageSurface::create(cairo::Format::Rgb24, 360, 240).unwrap();
        {
            let cr = cairo::Context::new(&surface).unwrap();
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.paint().unwrap();
            draw(&cr);
        }
        surface.flush();
        surface.data().unwrap().to_vec()
    }

    /// How far two pictures are apart: on average, and how many pixels in a thousand are clearly different.
    fn difference(first: &[u8], second: &[u8]) -> (f64, f64) {
        let pixels = (first.len() / 4) as f64;
        let apart = first.chunks_exact(4).zip(second.chunks_exact(4)).map(|(a, b)| (0..3).map(|part| a[part].abs_diff(b[part])).max().unwrap());
        let (sum, clear) = apart.fold((0.0, 0.0), |(sum, clear), apart| (sum + f64::from(apart), clear + f64::from(u8::from(apart > 96))));
        (sum / pixels, clear / pixels * 1000.0)
    }

    #[test]
    fn every_type_of_chart_looks_as_the_library_draws_it() {
        for (name, input) in all_charts() {
            let tree = chart_shapes(&input, 360.0, 240.0).unwrap();
            assert_eq!(unsupported_in(tree.root()), None, "{name}");
            let shapes = drawn(|cr| draw_chart_shapes(cr, &tree, (0.0, 0.0, 360.0, 240.0)));
            let library = image::load_from_memory(&render_chart_png(&input, 360.0, 240.0, 1.0).unwrap()).unwrap().to_rgba8();
            let library = crate::image_support::DecodedImageV1 { width: 360, height: 240, rgba: library.into_raw() };
            let library = crate::image_support::decoded_image_to_cairo_surface(&library).unwrap();
            let library = drawn(|cr| {
                cr.set_source_surface(&library, 0.0, 0.0).unwrap();
                cr.paint().unwrap();
            });
            let (average, clear) = difference(&shapes, &library);
            assert!(average < 1.0 && clear < 1.0, "{name}: {average:.2} apart on average, {clear:.2} in a thousand clearly");
            let blank = difference(&shapes, &vec![255; shapes.len()]).0;
            assert!(blank > 1.5, "{name} is nearly blank: {blank:.2}");
        }
    }

    #[test]
    fn a_long_line_drawn_in_pieces_looks_like_the_whole() {
        let points: Vec<String> = (0..1000).map(|x| format!("{},{:.2}", f64::from(x) * 0.36, 120.0 + 90.0 * (f64::from(x) / 9.0).sin())).collect();
        let line = |opacity: &str| {
            let svg = format!(
                r##"<svg xmlns="http://www.w3.org/2000/svg" width="360" height="240"><polyline points="{}" fill="none" stroke="#205080" stroke-width="2"{opacity}/></svg>"##,
                points.join(" ")
            );
            let tree = usvg::Tree::from_str(&svg, &usvg::Options::default()).unwrap();
            drawn(|cr| draw_chart_shapes(cr, &tree, (0.0, 0.0, 360.0, 240.0)))
        };
        // A line that is a little see-through is drawn whole.
        let (average, clear) = difference(&line(""), &line(r#" stroke-opacity="0.999""#));
        assert!(average < 0.2 && clear < 0.1, "{average:.3} apart on average, {clear:.3} in a thousand clearly");
    }
}
