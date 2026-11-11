//! Aligning a widget to the page: the calculation behind the Align dialog.
//!
//! A widget's frame stores one chosen point of the box (its origin: a corner, an edge middle or
//! the center) as x and y. To align the box, the new top-left position is worked out from the box
//! itself, and the frame is then written back with the same origin point.

use crate::state::{InsetsV1, LengthV1, PageFrameV1, RectV1, length_to_points};

/// Where along the width the widget goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlignH {
    Left,
    Center,
    Right,
}

/// Where along the height the widget goes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum AlignV {
    Top,
    Middle,
    Bottom,
}

/// The nine places the Align dialog offers: each corner, the middle of each edge, and the center.
pub(crate) const ALIGN_POSITIONS: [(AlignV, AlignH); 9] = [
    (AlignV::Top, AlignH::Left),
    (AlignV::Top, AlignH::Center),
    (AlignV::Top, AlignH::Right),
    (AlignV::Middle, AlignH::Left),
    (AlignV::Middle, AlignH::Center),
    (AlignV::Middle, AlignH::Right),
    (AlignV::Bottom, AlignH::Left),
    (AlignV::Bottom, AlignH::Center),
    (AlignV::Bottom, AlignH::Right),
];

/// The area a widget is aligned within, in points from the page's top-left corner.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct AlignArea {
    pub(crate) left: f64,
    pub(crate) top: f64,
    pub(crate) right: f64,
    pub(crate) bottom: f64,
}

impl AlignArea {
    /// The area inside the page margins, or the whole page when `ignore_margins` is set.
    pub(crate) fn of_page(page_width: f64, page_height: f64, margins: &InsetsV1, ignore_margins: bool) -> Self {
        if ignore_margins {
            return Self { left: 0.0, top: 0.0, right: page_width, bottom: page_height };
        }
        Self {
            left: length_to_points(margins.left),
            top: length_to_points(margins.top),
            right: page_width - length_to_points(margins.right),
            bottom: page_height - length_to_points(margins.bottom),
        }
    }
}

/// Returns the frame moved so that its box sits at the chosen place in the area.
///
/// The size and the origin point are kept; only the position changes. For example a frame whose
/// origin is its center, aligned to the right edge, is moved so its right side touches the edge,
/// which puts the stored center half a width inside it.
pub(crate) fn align_frame(frame: &PageFrameV1, vertical: AlignV, horizontal: AlignH, area: AlignArea) -> PageFrameV1 {
    let rect = frame.to_top_left_rect();
    let (width, height) = (length_to_points(rect.width), length_to_points(rect.height));
    let left = match horizontal {
        AlignH::Left => area.left,
        AlignH::Center => (area.left + area.right - width) / 2.0,
        AlignH::Right => area.right - width,
    };
    let top = match vertical {
        AlignV::Top => area.top,
        AlignV::Middle => (area.top + area.bottom - height) / 2.0,
        AlignV::Bottom => area.bottom - height,
    };
    let moved = RectV1::new(LengthV1::points(left), LengthV1::points(top), rect.width, rect.height);
    PageFrameV1::from_top_left_rect_with_origin(moved, frame.origin)
}

#[cfg(test)]
mod tests {
    use super::{ALIGN_POSITIONS, AlignArea, AlignH, AlignV, align_frame};
    use crate::state::{FrameOriginV1, InsetsV1, LengthV1, PageFrameV1, length_to_points};

    fn frame(origin: FrameOriginV1, x: f64, y: f64, width: f64, height: f64) -> PageFrameV1 {
        PageFrameV1::new(origin, LengthV1::points(x), LengthV1::points(y), LengthV1::points(width), LengthV1::points(height))
    }

    /// The box's top-left corner and size, whatever the origin is.
    fn boxed(frame: &PageFrameV1) -> (f64, f64, f64, f64) {
        let rect = frame.to_top_left_rect();
        (length_to_points(rect.x), length_to_points(rect.y), length_to_points(rect.width), length_to_points(rect.height))
    }

    fn letter_with_margins(ignore: bool) -> AlignArea {
        AlignArea::of_page(612.0, 792.0, &InsetsV1::all(LengthV1::points(72.0)), ignore)
    }

    #[test]
    fn the_area_is_inside_the_margins_unless_they_are_ignored() {
        let inside = letter_with_margins(false);
        assert_eq!((inside.left, inside.top, inside.right, inside.bottom), (72.0, 72.0, 540.0, 720.0));
        let whole = letter_with_margins(true);
        assert_eq!((whole.left, whole.top, whole.right, whole.bottom), (0.0, 0.0, 612.0, 792.0));
    }

    #[test]
    fn every_corner_edge_and_the_center_put_the_box_where_it_says() {
        let area = letter_with_margins(false);
        let start = frame(FrameOriginV1::TopLeft, 200.0, 300.0, 100.0, 50.0);
        for (vertical, horizontal) in ALIGN_POSITIONS {
            let (left, top, width, height) = boxed(&align_frame(&start, vertical, horizontal, area));
            assert_eq!((width, height), (100.0, 50.0), "the size is kept");
            let expected_left = match horizontal {
                AlignH::Left => 72.0,
                AlignH::Center => 72.0 + (468.0 - 100.0) / 2.0,
                AlignH::Right => 540.0 - 100.0,
            };
            let expected_top = match vertical {
                AlignV::Top => 72.0,
                AlignV::Middle => 72.0 + (648.0 - 50.0) / 2.0,
                AlignV::Bottom => 720.0 - 50.0,
            };
            assert!((left - expected_left).abs() < 1e-9 && (top - expected_top).abs() < 1e-9, "{vertical:?} {horizontal:?}");
        }
    }

    #[test]
    fn the_box_lands_in_the_same_place_whichever_point_of_it_the_frame_stores() {
        let area = letter_with_margins(true);
        for origin in [FrameOriginV1::TopLeft, FrameOriginV1::Center, FrameOriginV1::BottomRight] {
            let start = frame(origin, 300.0, 400.0, 120.0, 60.0);
            let moved = align_frame(&start, AlignV::Bottom, AlignH::Right, area);
            assert_eq!(moved.origin, origin, "the origin point is kept");
            let (left, top, width, height) = boxed(&moved);
            assert!((left + width - 612.0).abs() < 1e-9, "the right side touches the page edge for {origin:?}");
            assert!((top + height - 792.0).abs() < 1e-9, "the bottom touches the page edge for {origin:?}");
        }
        // A center-origin frame stores the center, half a size in from the edge.
        let centered = align_frame(&frame(FrameOriginV1::Center, 0.0, 0.0, 120.0, 60.0), AlignV::Top, AlignH::Left, area);
        assert_eq!((length_to_points(centered.x), length_to_points(centered.y)), (60.0, 30.0));
    }
}
