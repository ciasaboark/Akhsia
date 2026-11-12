//! Moves and resizes page objects when a page set's paper size or orientation changes.

use crate::state::{LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, PageSetupV1, RectV1, length_to_points};
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;

/// An object at least this fraction of the old content length is treated as spanning it.
const SPAN_FRACTION: f64 = 0.9;

/// The printable area of a page: where it starts and how long it is, per axis, in points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct ContentBox {
    left: f64,
    top: f64,
    width: f64,
    height: f64,
}

/// Returns the area inside the margins for one page setup.
fn content_box(setup: &PageSetupV1) -> ContentBox {
    let (page_width, page_height) = page_size_points(setup);
    let left = length_to_points(setup.margins.left);
    let right = length_to_points(setup.margins.right);
    let top = length_to_points(setup.margins.top);
    let bottom = length_to_points(setup.margins.bottom);
    ContentBox {
        left,
        top,
        width: (page_width - left - right).max(1.0),
        height: (page_height - top - bottom).max(1.0),
    }
}

/// Maps one axis of an object from the old content span to the new one.
///
/// Objects that spanned the old content area span the new one. Others keep their size (but never
/// exceed the new area) and keep their distance from the nearest edge, so something in the top
/// right of the old page stays in the top right of the new one.
fn map_axis(position: f64, size: f64, old_start: f64, old_len: f64, new_start: f64, new_len: f64) -> (f64, f64) {
    if size >= old_len * SPAN_FRACTION {
        return (new_start, new_len);
    }
    let new_size = size.min(new_len);
    let center_fraction = (position + size / 2.0 - old_start) / old_len;
    let new_position = if center_fraction < 1.0 / 3.0 {
        new_start + (position - old_start)
    } else if center_fraction > 2.0 / 3.0 {
        let distance_from_end = (old_start + old_len) - (position + size);
        new_start + new_len - new_size - distance_from_end
    } else {
        new_start + center_fraction * new_len - new_size / 2.0
    };
    let max_position = (new_start + new_len - new_size).max(new_start);
    (new_position.clamp(new_start, max_position), new_size)
}

/// Adapts every object to a new page setup so nothing is left off the page or wider than it.
pub(crate) fn adapt_objects_to_page_setup(
    objects: &mut [PageObjectV1],
    old_setup: &PageSetupV1,
    new_setup: &PageSetupV1,
) {
    let old = content_box(old_setup);
    let new = content_box(new_setup);
    if old == new {
        return;
    }
    for object in objects.iter_mut() {
        let rect = object.top_left_rect();
        let (x, y) = (length_to_points(rect.x), length_to_points(rect.y));
        let (width, height) = (length_to_points(rect.width), length_to_points(rect.height));
        let (new_x, new_width) = map_axis(x, width, old.left, old.width, new.left, new.width);
        let (new_y, new_height) = map_axis(y, height, old.top, old.height, new.top, new.height);
        if let PageObjectKindV1::Line(line) = &mut object.kind {
            // A line's endpoints carry its geometry; map the span of each axis and keep the ends.
            let (sx, ex) = (length_to_points(line.start.x), length_to_points(line.end.x));
            let (sy, ey) = (length_to_points(line.start.y), length_to_points(line.end.y));
            let (low_x, high_x) = (sx.min(ex), sx.max(ex));
            let (low_y, high_y) = (sy.min(ey), sy.max(ey));
            let (mx, mw) = map_axis(low_x, high_x - low_x, old.left, old.width, new.left, new.width);
            let (my, mh) = map_axis(low_y, high_y - low_y, old.top, old.height, new.top, new.height);
            let (start_x, end_x) = if sx <= ex { (mx, mx + mw) } else { (mx + mw, mx) };
            let (start_y, end_y) = if sy <= ey { (my, my + mh) } else { (my + mh, my) };
            line.start.x = LengthV1::points(start_x);
            line.end.x = LengthV1::points(end_x);
            line.start.y = LengthV1::points(start_y);
            line.end.y = LengthV1::points(end_y);
        }
        object.frame = PageFrameV1::from_top_left_rect_with_origin(
            RectV1::new(
                LengthV1::points(new_x),
                LengthV1::points(new_y),
                LengthV1::points(new_width),
                LengthV1::points(new_height),
            ),
            object.frame.origin,
        );
    }
}

#[cfg(test)]
mod tests {
    use super::{adapt_objects_to_page_setup, map_axis};
    use crate::state::{
        InsetsV1, LengthV1, PageObjectKindV1, PageObjectV1, PageOrientationV1, PageSetupV1,
        PaperSizeV1, RectV1, TextFrameObjectV1, length_to_points,
    };

    fn setup(paper: PaperSizeV1, orientation: PageOrientationV1) -> PageSetupV1 {
        PageSetupV1 {
            paper_size: paper,
            orientation,
            margins: InsetsV1::all(LengthV1::points(36.0)),
            ..PageSetupV1::default()
        }
    }

    fn object(x: f64, y: f64, w: f64, h: f64) -> PageObjectV1 {
        PageObjectV1::new(
            "o".to_string(),
            "p".to_string(),
            RectV1::new(
                LengthV1::points(x),
                LengthV1::points(y),
                LengthV1::points(w),
                LengthV1::points(h),
            ),
            PageObjectKindV1::TextFrame(TextFrameObjectV1::default()),
        )
    }

    fn rect_points(object: &PageObjectV1) -> (f64, f64, f64, f64) {
        let rect = object.top_left_rect();
        (
            length_to_points(rect.x),
            length_to_points(rect.y),
            length_to_points(rect.width),
            length_to_points(rect.height),
        )
    }

    #[test]
    fn a_widget_in_the_top_right_stays_in_the_top_right() {
        let old = setup(PaperSizeV1::Tabloid, PageOrientationV1::Landscape); // 1224 x 792
        let new = setup(PaperSizeV1::Tabloid, PageOrientationV1::Portrait); // 792 x 1224
        let mut objects = vec![object(1224.0 - 36.0 - 150.0, 36.0, 150.0, 30.0)];
        adapt_objects_to_page_setup(&mut objects, &old, &new);
        let (x, y, w, h) = rect_points(&objects[0]);
        assert_eq!((w, h), (150.0, 30.0));
        assert_eq!(y, 36.0);
        assert_eq!(x, 792.0 - 36.0 - 150.0);
    }

    #[test]
    fn spanning_widgets_fit_the_new_content_width_inside_the_margins() {
        let old = setup(PaperSizeV1::Tabloid, PageOrientationV1::Landscape);
        let new = setup(PaperSizeV1::Tabloid, PageOrientationV1::Portrait);
        let mut objects = vec![object(36.0, 80.0, 1152.0, 600.0)];
        adapt_objects_to_page_setup(&mut objects, &old, &new);
        let (x, _, w, _) = rect_points(&objects[0]);
        assert_eq!(x, 36.0);
        assert_eq!(w, 792.0 - 72.0);
    }

    #[test]
    fn narrow_widgets_never_exceed_the_new_area_and_bottom_widgets_stay_at_the_bottom() {
        let old = setup(PaperSizeV1::Letter, PageOrientationV1::Portrait); // 612 x 792
        let new = setup(PaperSizeV1::A5, PageOrientationV1::Portrait); // 420 x 595
        let mut objects = vec![object(300.0, 792.0 - 36.0 - 20.0, 250.0, 20.0)];
        adapt_objects_to_page_setup(&mut objects, &old, &new);
        let (x, y, w, h) = rect_points(&objects[0]);
        assert!(x >= 36.0 && x + w <= 420.0 - 36.0 + 0.001, "x {x} w {w}");
        assert!((y + h - (595.0 - 36.0)).abs() < 0.5, "bottom {}", y + h);
    }

    #[test]
    fn unchanged_content_area_leaves_objects_alone() {
        let same = setup(PaperSizeV1::Letter, PageOrientationV1::Portrait);
        let mut objects = vec![object(10.0, 10.0, 50.0, 50.0)];
        let before = objects.clone();
        adapt_objects_to_page_setup(&mut objects, &same, &same.clone());
        assert_eq!(objects, before);
    }

    #[test]
    fn map_axis_centers_middle_objects() {
        let (position, size) = map_axis(250.0, 100.0, 0.0, 600.0, 0.0, 300.0);
        assert_eq!(size, 100.0);
        assert!((position - 100.0).abs() < 1e-9);
    }
}
