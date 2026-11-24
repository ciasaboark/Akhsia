//! The icon and text a chart shows in its frame when it cannot draw a chart.
//!
//! A chart that is not set up yet shows a plain icon and what to do next. A chart that failed to
//! draw shows an error icon and says so, so a broken chart is not mistaken for an empty one.

use std::cell::RefCell;
use std::collections::HashMap;

use relm4::gtk::cairo;
use relm4::gtk::pango;

/// The icon of a chart that is not set up yet.
const CHART_ICON: &str = include_str!("../../../../../resources/icons/scalable/actions/widget-chart-symbolic.svg");
/// The icon of a chart that failed to draw.
const ERROR_ICON: &str = include_str!("../../../../../resources/icons/scalable/actions/chart-error-symbolic.svg");

/// Why a chart shows a placeholder instead of a chart.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum ChartPlaceholder {
    /// No chart type has been chosen.
    ChooseType,
    /// A chart type is chosen but there is no data series yet.
    AddSeries,
    /// The chart has series but its data cannot be shown.
    NoData,
    /// The chart could not be drawn.
    Failed,
}

impl ChartPlaceholder {
    /// The text shown under the icon.
    pub(crate) fn text(self) -> &'static str {
        match self {
            Self::ChooseType => "Choose a chart type",
            Self::AddSeries => "Add a data series",
            Self::NoData => "There is no data to chart yet",
            Self::Failed => "The chart could not be drawn",
        }
    }

    /// Whether this is a failure, drawn in the error style.
    pub(crate) fn is_error(self) -> bool {
        self == Self::Failed
    }

    fn icon(self) -> &'static str {
        if self.is_error() { ERROR_ICON } else { CHART_ICON }
    }

    /// The colour of the icon, text and border, as `(red, green, blue)`.
    fn ink(self) -> (f64, f64, f64) {
        if self.is_error() { (0.75, 0.22, 0.17) } else { (0.42, 0.42, 0.45) }
    }

    /// The colour behind the icon and text.
    fn fill(self) -> (f64, f64, f64) {
        if self.is_error() { (0.99, 0.95, 0.94) } else { (0.97, 0.97, 0.98) }
    }
}

thread_local! {
    /// Icons already drawn, by what they look like, so each is made once.
    static ICONS: RefCell<HashMap<(ChartPlaceholder, u32), cairo::ImageSurface>> = RefCell::new(HashMap::new());
}

/// Returns the icon for a placeholder as a square surface of `pixels` pixels, in the placeholder's colour.
fn icon_surface(placeholder: ChartPlaceholder, pixels: u32) -> Option<cairo::ImageSurface> {
    if let Some(surface) = ICONS.with(|icons| icons.borrow().get(&(placeholder, pixels)).cloned()) {
        return Some(surface);
    }
    let (red, green, blue) = placeholder.ink();
    let colour = format!("#{:02x}{:02x}{:02x}", (red * 255.0) as u8, (green * 255.0) as u8, (blue * 255.0) as u8);
    // The icons draw in the colour they inherit, so the root element is given the one wanted.
    let svg = placeholder.icon().replacen("<svg ", &format!("<svg fill=\"{colour}\" "), 1);
    let tree = resvg::usvg::Tree::from_str(&svg, &resvg::usvg::Options::default()).ok()?;
    let mut pixmap = resvg::tiny_skia::Pixmap::new(pixels, pixels)?;
    let scale = pixels as f32 / tree.size().width().max(1.0);
    resvg::render(&tree, resvg::tiny_skia::Transform::from_scale(scale, scale), &mut pixmap.as_mut());
    // tiny-skia gives premultiplied RGBA; cairo wants premultiplied BGRA in memory order.
    let mut data = pixmap.take();
    for pixel in data.chunks_exact_mut(4) {
        pixel.swap(0, 2);
    }
    let surface =
        cairo::ImageSurface::create_for_data(data, cairo::Format::ARgb32, pixels as i32, pixels as i32, pixels as i32 * 4).ok()?;
    ICONS.with(|icons| icons.borrow_mut().insert((placeholder, pixels), surface.clone()));
    Some(surface)
}

/// Draws a placeholder filling the frame: a quiet box with an icon over a line of text. This is what
/// a page shows when it is viewed, printed or saved, so it never says more than the text above.
pub(crate) fn draw_placeholder(cr: &cairo::Context, x: f64, y: f64, width: f64, height: f64, placeholder: ChartPlaceholder, density: f64) {
    draw_placeholder_with_detail(cr, x, y, width, height, placeholder, density, None);
}

/// Draws a placeholder like [`draw_placeholder`], with a second line that says what is wrong. Only the
/// page editor passes one, since the person editing is the one who can fix it.
#[allow(clippy::too_many_arguments)]
pub(crate) fn draw_placeholder_with_detail(
    cr: &cairo::Context,
    x: f64,
    y: f64,
    width: f64,
    height: f64,
    placeholder: ChartPlaceholder,
    density: f64,
    detail: Option<&str>,
) {
    if width <= 0.0 || height <= 0.0 {
        return;
    }
    let (ink, fill) = (placeholder.ink(), placeholder.fill());
    let _ = cr.save();
    cr.rectangle(x, y, width, height);
    cr.clip_preserve();
    cr.set_source_rgb(fill.0, fill.1, fill.2);
    let _ = cr.fill();

    // A dashed border marks the frame, as the page shows where an empty widget is.
    cr.set_source_rgba(ink.0, ink.1, ink.2, 0.55);
    cr.set_line_width(1.0);
    cr.set_dash(&[4.0, 3.0], 0.0);
    cr.rectangle(x + 0.5, y + 0.5, (width - 1.0).max(0.0), (height - 1.0).max(0.0));
    let _ = cr.stroke();
    cr.set_dash(&[], 0.0);

    let icon_size = (width.min(height) * 0.35).clamp(0.0, 28.0);
    let font_size = 11.0;
    let layout = pangocairo::functions::create_layout(cr);
    let mut font = pango::FontDescription::new();
    font.set_family("Sans");
    font.set_absolute_size(font_size * f64::from(pango::SCALE));
    layout.set_font_description(Some(&font));
    layout.set_width(((width - 16.0).max(10.0) * f64::from(pango::SCALE)) as i32);
    layout.set_wrap(pango::WrapMode::WordChar);
    layout.set_alignment(pango::Alignment::Center);
    match detail {
        Some(detail) => layout.set_text(&format!("{}\n{detail}", placeholder.text())),
        None => layout.set_text(placeholder.text()),
    }
    let (_, text_height) = layout.pixel_size();
    let text_height = f64::from(text_height);

    let show_text = height >= icon_size + text_height + 12.0 && width >= 60.0;
    let gap = 6.0;
    let content_height = if show_text { icon_size + gap + text_height } else { icon_size };
    let top = y + ((height - content_height) / 2.0).max(0.0);

    if icon_size >= 8.0
        && let Some(icon) = icon_surface(placeholder, (icon_size * density).round().max(8.0) as u32)
    {
        let _ = cr.save();
        cr.translate(x + (width - icon_size) / 2.0, top);
        cr.scale(icon_size / f64::from(icon.width()), icon_size / f64::from(icon.height()));
        let _ = cr.set_source_surface(&icon, 0.0, 0.0);
        let _ = cr.paint();
        let _ = cr.restore();
    }
    if show_text {
        cr.set_source_rgb(ink.0, ink.1, ink.2);
        cr.move_to(x + 8.0, top + icon_size + gap);
        pangocairo::functions::show_layout(cr, &layout);
    }
    let _ = cr.restore();
}

#[cfg(test)]
mod tests {
    use super::*;

    fn painted(surface: &mut cairo::ImageSurface, x: usize, y: usize) -> [u8; 4] {
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().unwrap();
        let at = y * stride + x * 4;
        [data[at], data[at + 1], data[at + 2], data[at + 3]]
    }

    fn draw(placeholder: ChartPlaceholder) -> cairo::ImageSurface {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 300, 200).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_placeholder(&cr, 20.0, 20.0, 240.0, 140.0, placeholder, 2.0);
        surface
    }

    #[test]
    fn a_placeholder_fills_its_frame_and_stays_inside_it() {
        let mut surface = draw(ChartPlaceholder::ChooseType);
        assert_eq!(painted(&mut surface, 30, 30)[3], 255, "the frame is filled");
        assert_eq!(painted(&mut surface, 5, 5)[3], 0, "nothing outside it");
        assert_eq!(painted(&mut surface, 280, 100)[3], 0);
    }

    #[test]
    fn the_icon_and_the_text_are_drawn_in_the_middle() {
        let mut surface = draw(ChartPlaceholder::AddSeries);
        let background = painted(&mut surface, 30, 30);
        let mut changed = 0;
        for y in 40..150 {
            for x in 60..220 {
                if painted(&mut surface, x, y) != background {
                    changed += 1;
                }
            }
        }
        assert!(changed > 100, "an icon and a line of text change the background ({changed} pixels)");
    }

    #[test]
    fn a_failure_is_drawn_in_the_error_colours_and_says_so() {
        let mut normal = draw(ChartPlaceholder::AddSeries);
        let mut error = draw(ChartPlaceholder::Failed);
        assert_ne!(painted(&mut normal, 30, 30), painted(&mut error, 30, 30), "the error box has its own colour");
        assert!(ChartPlaceholder::Failed.is_error() && !ChartPlaceholder::ChooseType.is_error());
        assert!(ChartPlaceholder::Failed.text().contains("could not be drawn"));
    }

    #[test]
    fn only_a_placeholder_drawn_with_detail_says_more_and_the_plain_one_never_does() {
        let count_ink = |detail: Option<&str>| {
            let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 300, 200).unwrap();
            let cr = cairo::Context::new(&surface).unwrap();
            draw_placeholder_with_detail(&cr, 20.0, 20.0, 240.0, 160.0, ChartPlaceholder::NoData, 2.0, detail);
            drop(cr);
            let background = painted(&mut surface, 30, 30);
            let mut changed = 0;
            for y in 22..178 {
                for x in 22..258 {
                    if painted(&mut surface, x, y) != background {
                        changed += 1;
                    }
                }
            }
            changed
        };
        let plain = count_ink(None);
        assert!(count_ink(Some("Series 1: The column Day is not in the query's result")) > plain, "the detail adds a line");
        // The plain function is the one pages that are viewed or printed use, and it takes no detail.
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 300, 200).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_placeholder(&cr, 20.0, 20.0, 240.0, 160.0, ChartPlaceholder::NoData, 2.0);
        drop(cr);
        let background = painted(&mut surface, 30, 30);
        let mut changed = 0;
        for y in 22..178 {
            for x in 22..258 {
                if painted(&mut surface, x, y) != background {
                    changed += 1;
                }
            }
        }
        assert_eq!(changed, plain);
    }

    #[test]
    fn a_tiny_frame_shows_only_the_icon_and_a_zero_frame_nothing() {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 100, 100).unwrap();
        let cr = cairo::Context::new(&surface).unwrap();
        draw_placeholder(&cr, 10.0, 10.0, 40.0, 40.0, ChartPlaceholder::ChooseType, 1.0);
        draw_placeholder(&cr, 60.0, 60.0, 0.0, 30.0, ChartPlaceholder::ChooseType, 1.0);
    }

    #[test]
    fn every_placeholder_has_text() {
        for placeholder in
            [ChartPlaceholder::ChooseType, ChartPlaceholder::AddSeries, ChartPlaceholder::NoData, ChartPlaceholder::Failed]
        {
            assert!(!placeholder.text().is_empty());
        }
    }
}
