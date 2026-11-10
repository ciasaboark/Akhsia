use std::cell::RefCell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{
    EditHistory, FrameOriginV1, LengthV1, PageFrameV1, PageObjectKindV1, PageObjectV1, PageSetupV1,
    RectV1,
};
use crate::ui::workspace::page_layout::common::geometry::length_to_points;
use crate::ui::workspace::page_layout::editor::{
    EditorBehaviorState, EditorViewportState, MIN_OBJECT_SIZE_PT, ObjectDragMode, PageEditorEdit,
    ResizeHandle, record_page_editor_edit,
};

/// Stores a page rectangle in point coordinates for editor hit-testing and drag math.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct PointRect {
    /// Left position in points.
    pub(crate) x: f64,
    /// Top position in points.
    pub(crate) y: f64,
    /// Width in points.
    pub(crate) width: f64,
    /// Height in points.
    pub(crate) height: f64,
}

/// Removes all children from a GTK box.
pub(crate) fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Selects the next hit-tested object at the provided screen coordinate.
pub(crate) fn select_object_at(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    screen_x: f64,
    screen_y: f64,
) -> Option<String> {
    let (page_x, page_y) = state.borrow().screen_to_page(screen_x, screen_y);
    let hits = hit_test_objects(objects, page_x, page_y);
    let mut state = state.borrow_mut();
    if hits.is_empty() {
        state.selected_object_id = None;
        return None;
    }

    let next_id = match state.selected_object_id.as_deref() {
        Some(current_id) => hits
            .iter()
            .position(|object| object.id == current_id)
            .map(|position| hits[(position + 1) % hits.len()].id.clone())
            .unwrap_or_else(|| hits[0].id.clone()),
        None => hits[0].id.clone(),
    };
    state.selected_object_id = Some(next_id.clone());
    Some(next_id)
}

/// Returns visible objects under a page coordinate, top-most object first.
pub(crate) fn hit_test_objects(
    objects: &[PageObjectV1],
    page_x: f64,
    page_y: f64,
) -> Vec<&PageObjectV1> {
    let mut hits: Vec<&PageObjectV1> = objects
        .iter()
        .filter(|object| {
            if !object.visible {
                return false;
            }
            // A line is picked by how close the point is to the line itself, not by a box.
            if let PageObjectKindV1::Line(line) = &object.kind {
                let reach = LINE_PICK_DISTANCE_POINTS + length_to_points(line.stroke.width) / 2.0;
                return distance_to_segment(
                    (page_x, page_y),
                    (length_to_points(line.start.x), length_to_points(line.start.y)),
                    (length_to_points(line.end.x), length_to_points(line.end.y)),
                ) <= reach;
            }
            rect_contains_point(&rect_to_points(&object.top_left_rect()), page_x, page_y)
        })
        .collect();

    // Higher z-index values render later, so they should be selected first.
    hits.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| a.id.cmp(&b.id)));
    hits
}

/// How close, in points, a click must be to a line to pick it.
const LINE_PICK_DISTANCE_POINTS: f64 = 4.0;

/// Returns the distance from a point to the nearest point of a line segment.
pub(crate) fn distance_to_segment(point: (f64, f64), start: (f64, f64), end: (f64, f64)) -> f64 {
    let (dx, dy) = (end.0 - start.0, end.1 - start.1);
    let length_squared = dx * dx + dy * dy;
    let t = if length_squared <= f64::EPSILON {
        0.0
    } else {
        (((point.0 - start.0) * dx + (point.1 - start.1) * dy) / length_squared).clamp(0.0, 1.0)
    };
    (point.0 - (start.0 + t * dx)).hypot(point.1 - (start.1 + t * dy))
}

/// Which handle of a line is being used: either end, or the middle that moves the whole line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum LineEnd {
    Start,
    End,
    Middle,
}

/// A line shorter than this on screen has no middle handle, so it cannot crowd the end handles.
const MIN_MIDDLE_HANDLE_SCREEN_PX: f64 = 64.0;

/// Returns the middle of a line when it is long enough on screen to carry a handle there.
pub(crate) fn line_middle_handle(line: &crate::state::LineObjectV1, zoom: f64) -> Option<(f64, f64)> {
    let (start_x, start_y) = (length_to_points(line.start.x), length_to_points(line.start.y));
    let (end_x, end_y) = (length_to_points(line.end.x), length_to_points(line.end.y));
    let long_enough = (end_x - start_x).hypot(end_y - start_y) * zoom >= MIN_MIDDLE_HANDLE_SCREEN_PX;
    long_enough.then_some(((start_x + end_x) / 2.0, (start_y + end_y) / 2.0))
}

/// Returns the end of the line whose drag handle is under a page coordinate.
pub(crate) fn line_handle_at(
    objects: &[PageObjectV1],
    object_id: &str,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<LineEnd> {
    let object = objects.iter().find(|object| object.id == object_id && object.visible)?;
    let PageObjectKindV1::Line(line) = &object.kind else { return None };
    // A little larger than the drawn handle, so it is easy to grab.
    let reach = handle_size_points(zoom) * 0.75;
    let near = |x: LengthV1, y: LengthV1| {
        (page_x - length_to_points(x)).hypot(page_y - length_to_points(y)) <= reach
    };
    // The end drawn last is on top, so it wins when the two overlap.
    if near(line.end.x, line.end.y) {
        Some(LineEnd::End)
    } else if near(line.start.x, line.start.y) {
        Some(LineEnd::Start)
    } else if let Some((middle_x, middle_y)) = line_middle_handle(line, zoom)
        && (page_x - middle_x).hypot(page_y - middle_y) <= reach
    {
        Some(LineEnd::Middle)
    } else {
        None
    }
}

/// Snaps one line end point to the grid and the margins, as the editor's snap options ask.
pub(crate) fn snap_line_point(
    objects: &[PageObjectV1],
    object_id: &str,
    page_setup: &PageSetupV1,
    point: (f64, f64),
    behavior: &EditorBehaviorState,
) -> (f64, f64) {
    let rect = PointRect { x: point.0, y: point.1, width: 0.0, height: 0.0 };
    let step = editor_grid_step_points(page_setup);
    let mut snapped = snap_moving_rect(objects, object_id, page_setup, FrameOriginV1::TopLeft, &rect, behavior, step);
    if behavior.snap_to_margins {
        // A line end may sit on the right and bottom margins too.
        let (width, height) = (page_width_points(page_setup), page_height_points(page_setup));
        let near = length_to_points(LengthV1::millimeters(3.0));
        let far = length_to_points(LengthV1::millimeters(5.0));
        snapped.x = snap_margin_axis(snapped.x, width - length_to_points(page_setup.margins.right), near, far, false);
        snapped.y = snap_margin_axis(snapped.y, height - length_to_points(page_setup.margins.bottom), near, far, false);
    }
    (snapped.x, snapped.y)
}

/// Returns the drag mode for a selected object at a page coordinate.
pub(crate) fn selected_object_drag_mode(
    rect: &PointRect,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<ObjectDragMode> {
    selected_resize_handle(rect, page_x, page_y, zoom)
        .map(ObjectDragMode::Resize)
        .or_else(|| rect_contains_point(rect, page_x, page_y).then_some(ObjectDragMode::Move))
}

/// Returns the current hover/drag interaction for the selected object.
pub(crate) fn selected_object_interaction(
    objects: &[PageObjectV1],
    selected_object_id: &str,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<ObjectDragMode> {
    let object = objects
        .iter()
        .find(|object| object.id == selected_object_id && object.visible)?;
    if matches!(object.kind, PageObjectKindV1::Line(_)) {
        // A line has no box to move or resize; only its end handles react.
        return None;
    }
    selected_object_drag_mode(
        &rect_to_points(&object.top_left_rect()),
        page_x,
        page_y,
        zoom,
    )
}

/// Returns the selected resize handle under a page coordinate.
pub(crate) fn selected_resize_handle(
    rect: &PointRect,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<ResizeHandle> {
    let half_size = handle_size_points(zoom) / 2.0;
    resize_handle_centers(rect)
        .into_iter()
        .find(|(_, x, y)| {
            page_x >= x - half_size
                && page_x <= x + half_size
                && page_y >= y - half_size
                && page_y <= y + half_size
        })
        .map(|(handle, _, _)| handle)
}

/// Returns all resize handle centers for one object rectangle.
pub(crate) fn resize_handle_centers(rect: &PointRect) -> [(ResizeHandle, f64, f64); 8] {
    let left = rect.x;
    let center_x = rect.x + rect.width / 2.0;
    let right = rect.x + rect.width;
    let top = rect.y;
    let center_y = rect.y + rect.height / 2.0;
    let bottom = rect.y + rect.height;
    [
        (ResizeHandle::NorthWest, left, top),
        (ResizeHandle::North, center_x, top),
        (ResizeHandle::NorthEast, right, top),
        (ResizeHandle::East, right, center_y),
        (ResizeHandle::SouthEast, right, bottom),
        (ResizeHandle::South, center_x, bottom),
        (ResizeHandle::SouthWest, left, bottom),
        (ResizeHandle::West, left, center_y),
    ]
}

/// Returns resize handle size in page points for a stable screen-space handle.
pub(crate) fn handle_size_points(zoom: f64) -> f64 {
    8.0 / zoom.max(0.10)
}

/// Applies a move or resize drag delta to an original object rectangle.
pub(crate) fn transformed_drag_rect(
    mode: ObjectDragMode,
    original: &PointRect,
    dx: f64,
    dy: f64,
) -> PointRect {
    match mode {
        ObjectDragMode::Move => PointRect {
            x: original.x + dx,
            y: original.y + dy,
            width: original.width,
            height: original.height,
        },
        ObjectDragMode::Resize(handle) => resized_rect(handle, original, dx, dy),
    }
}

/// Applies the configured snapping rules to one drag rectangle.
pub(crate) fn snap_drag_rect(
    objects: &[PageObjectV1],
    selected_object_id: &str,
    page_setup: &PageSetupV1,
    mode: ObjectDragMode,
    origin: FrameOriginV1,
    rect: &PointRect,
    behavior: &EditorBehaviorState,
) -> PointRect {
    let step = editor_grid_step_points(page_setup);
    match mode {
        ObjectDragMode::Move => snap_moving_rect(
            objects,
            selected_object_id,
            page_setup,
            origin,
            rect,
            behavior,
            step,
        ),
        ObjectDragMode::Resize(handle) => snap_resizing_rect(
            objects,
            selected_object_id,
            page_setup,
            handle,
            rect,
            behavior,
            step,
        ),
    }
}

/// Snaps a move drag without changing the object size.
pub(crate) fn snap_moving_rect(
    objects: &[PageObjectV1],
    selected_object_id: &str,
    page_setup: &PageSetupV1,
    origin: FrameOriginV1,
    rect: &PointRect,
    behavior: &EditorBehaviorState,
    step: f64,
) -> PointRect {
    let mut snapped = *rect;
    let (x_factor, y_factor) = origin.factors();
    let origin_x = rect.x + rect.width * x_factor;
    let origin_y = rect.y + rect.height * y_factor;
    if behavior.snap_to_grid {
        let snapped_origin_x = snap_value_to_step(origin_x, step);
        let snapped_origin_y = snap_value_to_step(origin_y, step);
        snapped.x += snapped_origin_x - origin_x;
        snapped.y += snapped_origin_y - origin_y;
    }
    if behavior.snap_to_objects {
        snapped.x = snap_position_to_object_edges(
            snapped.x,
            &nearby_object_edges(objects, selected_object_id).horizontal,
            step * 1.5,
        )
        .unwrap_or(snapped.x);
        snapped.y = snap_position_to_object_edges(
            snapped.y,
            &nearby_object_edges(objects, selected_object_id).vertical,
            step * 1.5,
        )
        .unwrap_or(snapped.y);
    }
    if behavior.snap_to_margins {
        snapped.x = snap_margin_axis(
            snapped.x,
            length_to_points(page_setup.margins.left),
            length_to_points(LengthV1::millimeters(3.0)),
            length_to_points(LengthV1::millimeters(5.0)),
            true,
        );
        snapped.y = snap_margin_axis(
            snapped.y,
            length_to_points(page_setup.margins.top),
            length_to_points(LengthV1::millimeters(3.0)),
            length_to_points(LengthV1::millimeters(5.0)),
            true,
        );
    }
    snapped
}

/// Snaps one resizing drag by only adjusting the active edge or edges.
pub(crate) fn snap_resizing_rect(
    objects: &[PageObjectV1],
    selected_object_id: &str,
    page_setup: &PageSetupV1,
    handle: ResizeHandle,
    rect: &PointRect,
    behavior: &EditorBehaviorState,
    step: f64,
) -> PointRect {
    let mut left = rect.x;
    let mut top = rect.y;
    let mut right = rect.x + rect.width;
    let mut bottom = rect.y + rect.height;
    let edges = nearby_object_edges(objects, selected_object_id);
    let tolerance = step * 1.5;
    let inside_tolerance = length_to_points(LengthV1::millimeters(3.0));
    let outside_tolerance = length_to_points(LengthV1::millimeters(5.0));

    if behavior.snap_to_grid {
        if matches!(
            handle,
            ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest
        ) {
            left = snap_value_to_step(left, step);
        }
        if matches!(
            handle,
            ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast
        ) {
            right = snap_value_to_step(right, step);
        }
        if matches!(
            handle,
            ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast
        ) {
            top = snap_value_to_step(top, step);
        }
        if matches!(
            handle,
            ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast
        ) {
            bottom = snap_value_to_step(bottom, step);
        }
    }
    if behavior.snap_to_objects {
        if matches!(
            handle,
            ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest
        ) {
            left =
                snap_position_to_object_edges(left, &edges.horizontal, tolerance).unwrap_or(left);
        }
        if matches!(
            handle,
            ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast
        ) {
            right =
                snap_position_to_object_edges(right, &edges.horizontal, tolerance).unwrap_or(right);
        }
        if matches!(
            handle,
            ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast
        ) {
            top = snap_position_to_object_edges(top, &edges.vertical, tolerance).unwrap_or(top);
        }
        if matches!(
            handle,
            ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast
        ) {
            bottom =
                snap_position_to_object_edges(bottom, &edges.vertical, tolerance).unwrap_or(bottom);
        }
    }
    if behavior.snap_to_margins {
        let page_left = length_to_points(page_setup.margins.left);
        let page_top = length_to_points(page_setup.margins.top);
        let page_right =
            (page_width_points(page_setup) - length_to_points(page_setup.margins.right)).max(0.0);
        let page_bottom =
            (page_height_points(page_setup) - length_to_points(page_setup.margins.bottom)).max(0.0);
        if matches!(
            handle,
            ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest
        ) {
            left = snap_margin_axis(left, page_left, inside_tolerance, outside_tolerance, true);
        }
        if matches!(
            handle,
            ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast
        ) {
            top = snap_margin_axis(top, page_top, inside_tolerance, outside_tolerance, true);
        }
        if matches!(
            handle,
            ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast
        ) {
            right = snap_margin_axis(
                right,
                page_right,
                inside_tolerance,
                outside_tolerance,
                false,
            );
        }
        if matches!(
            handle,
            ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast
        ) {
            bottom = snap_margin_axis(
                bottom,
                page_bottom,
                inside_tolerance,
                outside_tolerance,
                false,
            );
        }
    }
    match handle {
        ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest => {
            left = left.min(right - MIN_OBJECT_SIZE_PT);
        }
        _ => {
            right = right.max(left + MIN_OBJECT_SIZE_PT);
        }
    }
    match handle {
        ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast => {
            top = top.min(bottom - MIN_OBJECT_SIZE_PT);
        }
        _ => {
            bottom = bottom.max(top + MIN_OBJECT_SIZE_PT);
        }
    }
    PointRect {
        x: left,
        y: top,
        width: (right - left).max(MIN_OBJECT_SIZE_PT),
        height: (bottom - top).max(MIN_OBJECT_SIZE_PT),
    }
}

/// Returns the page width in points for one page setup.
pub(crate) fn page_width_points(setup: &PageSetupV1) -> f64 {
    setup
        .paper_size
        .points()
        .map(|(width, _)| width)
        .unwrap_or(612.0)
}

/// Returns the page height in points for one page setup.
pub(crate) fn page_height_points(setup: &PageSetupV1) -> f64 {
    setup
        .paper_size
        .points()
        .map(|(_, height)| height)
        .unwrap_or(792.0)
}

/// Rounds one value to the nearest grid step.
pub(crate) fn snap_value_to_step(value: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return value;
    }
    (value / step).round() * step
}

/// Snaps one axis toward a margin line using inside and outside resistance bands.
pub(crate) fn snap_margin_axis(
    value: f64,
    target: f64,
    inside_tolerance: f64,
    outside_tolerance: f64,
    is_min_edge: bool,
) -> f64 {
    let distance = value - target;
    if is_min_edge {
        if (0.0..=inside_tolerance).contains(&distance)
            || (-outside_tolerance..0.0).contains(&distance)
        {
            return target;
        }
    } else if (-inside_tolerance..=0.0).contains(&distance)
        || (0.0..=outside_tolerance).contains(&distance)
    {
        return target;
    }
    value
}

/// Snaps one coordinate to nearby object or guide positions.
pub(crate) fn snap_position_to_object_edges(
    value: f64,
    edges: &[f64],
    tolerance: f64,
) -> Option<f64> {
    let mut best: Option<f64> = None;
    for edge in edges {
        let delta = edge - value;
        if delta.abs() <= tolerance {
            best = Some(match best {
                Some(current) if current.abs() <= delta.abs() => current,
                _ => delta,
            });
        }
    }
    best.map(|delta| value + delta)
}

/// Returns the page-space point that should be highlighted while dragging.
pub(crate) fn drag_snap_point_for_rect(
    mode: ObjectDragMode,
    origin: FrameOriginV1,
    rect: &PointRect,
) -> (f64, f64) {
    match mode {
        ObjectDragMode::Move => {
            let (x_factor, y_factor) = origin.factors();
            (
                rect.x + rect.width * x_factor,
                rect.y + rect.height * y_factor,
            )
        }
        ObjectDragMode::Resize(handle) => {
            let left = rect.x;
            let top = rect.y;
            let right = rect.x + rect.width;
            let bottom = rect.y + rect.height;
            let center_x = rect.x + rect.width / 2.0;
            let center_y = rect.y + rect.height / 2.0;
            match handle {
                ResizeHandle::NorthWest => (left, top),
                ResizeHandle::North => (center_x, top),
                ResizeHandle::NorthEast => (right, top),
                ResizeHandle::East => (right, center_y),
                ResizeHandle::SouthEast => (right, bottom),
                ResizeHandle::South => (center_x, bottom),
                ResizeHandle::SouthWest => (left, bottom),
                ResizeHandle::West => (left, center_y),
            }
        }
    }
}

/// Collects nearby horizontal and vertical object edges for snapping.
pub(crate) fn nearby_object_edges(
    objects: &[PageObjectV1],
    selected_object_id: &str,
) -> NearbyObjectEdges {
    let mut edges = NearbyObjectEdges::default();
    for object in objects
        .iter()
        .filter(|object| object.id != selected_object_id && object.visible)
    {
        let rect = rect_to_points(&object.top_left_rect());
        edges.horizontal.extend([rect.x, rect.x + rect.width]);
        edges.vertical.extend([rect.y, rect.y + rect.height]);
    }
    edges
}

/// Holds the nearby object edges used while snapping.
#[derive(Default)]
pub(crate) struct NearbyObjectEdges {
    /// Nearby x-axis edges.
    pub(crate) horizontal: Vec<f64>,
    /// Nearby y-axis edges.
    pub(crate) vertical: Vec<f64>,
}

/// Resizes a rectangle from one of its resize handles while preserving minimum dimensions.
pub(crate) fn resized_rect(
    handle: ResizeHandle,
    original: &PointRect,
    dx: f64,
    dy: f64,
) -> PointRect {
    let mut left = original.x;
    let mut top = original.y;
    let mut right = original.x + original.width;
    let mut bottom = original.y + original.height;

    match handle {
        ResizeHandle::NorthWest => {
            left += dx;
            top += dy;
        }
        ResizeHandle::North => top += dy,
        ResizeHandle::NorthEast => {
            right += dx;
            top += dy;
        }
        ResizeHandle::East => right += dx,
        ResizeHandle::SouthEast => {
            right += dx;
            bottom += dy;
        }
        ResizeHandle::South => bottom += dy,
        ResizeHandle::SouthWest => {
            left += dx;
            bottom += dy;
        }
        ResizeHandle::West => left += dx,
    }

    if right - left < MIN_OBJECT_SIZE_PT {
        match handle {
            ResizeHandle::NorthWest | ResizeHandle::West | ResizeHandle::SouthWest => {
                left = right - MIN_OBJECT_SIZE_PT;
            }
            _ => right = left + MIN_OBJECT_SIZE_PT,
        }
    }
    if bottom - top < MIN_OBJECT_SIZE_PT {
        match handle {
            ResizeHandle::NorthWest | ResizeHandle::North | ResizeHandle::NorthEast => {
                top = bottom - MIN_OBJECT_SIZE_PT;
            }
            _ => bottom = top + MIN_OBJECT_SIZE_PT,
        }
    }

    PointRect {
        x: left,
        y: top,
        width: right - left,
        height: bottom - top,
    }
}

/// Writes a dragged top-left rectangle back to one page object while preserving its origin.
pub(crate) fn update_object_frame_from_drag(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    rect: &PointRect,
) {
    let origin = objects
        .borrow()
        .iter()
        .find(|object| object.id == object_id)
        .map(|object| object.frame.origin)
        .unwrap_or_default();
    set_object_frame(
        objects,
        object_id,
        PageFrameV1::from_top_left_rect_with_origin(rect_from_points(rect), origin),
    );
}

/// Updates one selected page-frame object from the inspector and records the edit.
pub(crate) fn update_object_frame_from_inspector(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    frame: PageFrameV1,
) {
    let edit = update_object_frame_from_inspector_without_recording(objects, object_id, frame);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateObjectFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected page-frame object and returns the before/after snapshots if it changed.
fn update_object_frame_from_inspector_without_recording(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    frame: PageFrameV1,
) -> Option<(String, PageFrameV1, PageFrameV1)> {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    let before = object.frame.clone();
    if before != frame {
        object.frame = frame.clone();
        return Some((page_id, before, frame));
    }
    None
}

/// Applies the first available cursor from a platform-specific list.
pub(crate) fn set_cursor_from_names(widget: &gtk::Widget, names: Option<&[&str]>) {
    let Some(names) = names else {
        widget.set_cursor(None);
        return;
    };
    if let Some(cursor) = names
        .iter()
        .find_map(|name| gtk::gdk::Cursor::from_name(name, None))
    {
        widget.set_cursor(Some(&cursor));
    }
}

/// Checks whether a point in page coordinates falls within one object rectangle.
pub(crate) fn rect_contains_point(rect: &PointRect, x: f64, y: f64) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

/// Applies or clears the cursor used while the user is panning the editor.
pub(crate) fn set_pan_cursor(widget: &impl IsA<gtk::Widget>, active: bool) {
    if !active {
        widget.set_cursor(None);
        return;
    }

    if let Some(cursor) = ["grabbing", "move", "all-scroll"]
        .iter()
        .find_map(|name| gtk::gdk::Cursor::from_name(name, None))
    {
        widget.set_cursor(Some(&cursor));
    }
}

/// Returns the cursor names for a drag mode so the editor can pick a platform-appropriate cursor.
pub(crate) fn cursor_names_for_drag_mode(mode: ObjectDragMode) -> &'static [&'static str] {
    match mode {
        ObjectDragMode::Move => &["move", "all-scroll", "grab"],
        ObjectDragMode::Resize(ResizeHandle::NorthWest) => &["nw-resize", "top_left_corner"],
        ObjectDragMode::Resize(ResizeHandle::North) => &["n-resize", "top_side"],
        ObjectDragMode::Resize(ResizeHandle::NorthEast) => &["ne-resize", "top_right_corner"],
        ObjectDragMode::Resize(ResizeHandle::East) => &["e-resize", "right_side"],
        ObjectDragMode::Resize(ResizeHandle::SouthEast) => &["se-resize", "bottom_right_corner"],
        ObjectDragMode::Resize(ResizeHandle::South) => &["s-resize", "bottom_side"],
        ObjectDragMode::Resize(ResizeHandle::SouthWest) => &["sw-resize", "bottom_left_corner"],
        ObjectDragMode::Resize(ResizeHandle::West) => &["w-resize", "left_side"],
    }
}

/// Converts an object rectangle into point coordinates.
pub(crate) fn rect_to_points(rect: &RectV1) -> PointRect {
    PointRect {
        x: length_to_points(rect.x),
        y: length_to_points(rect.y),
        width: length_to_points(rect.width),
        height: length_to_points(rect.height),
    }
}

/// Converts a point-space editor rectangle back into a stored layout rectangle.
pub(crate) fn rect_from_points(rect: &PointRect) -> RectV1 {
    RectV1::new(
        LengthV1::points(rect.x),
        LengthV1::points(rect.y),
        LengthV1::points(rect.width),
        LengthV1::points(rect.height),
    )
}

/// Returns the page grid step in points for the current page setup.
fn editor_grid_step_points(setup: &PageSetupV1) -> f64 {
    match setup.unit_system {
        crate::state::PageUnitSystemV1::Metric => length_to_points(LengthV1::millimeters(1.0)),
        crate::state::PageUnitSystemV1::UsCustomary => {
            length_to_points(LengthV1::inches(1.0 / 8.0))
        }
    }
}

/// Writes one object's new frame into the object list.
fn set_object_frame(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, frame: PageFrameV1) {
    if let Some(object) = objects
        .borrow_mut()
        .iter_mut()
        .find(|object| object.id == object_id)
    {
        object.frame = frame;
    }
}

#[cfg(test)]
mod line_tests {
    use super::*;
    use crate::state::{LineObjectV1, StrokeV1};

    fn line_object(x1: f64, y1: f64, x2: f64, y2: f64) -> PageObjectV1 {
        let mut line = LineObjectV1::horizontal(
            LengthV1::points(y1),
            LengthV1::points(x1),
            LengthV1::points(x2),
            StrokeV1::default(),
        );
        line.end.y = LengthV1::points(y2);
        PageObjectV1::new(
            "line-1".to_string(),
            "page-1".to_string(),
            RectV1::new(LengthV1::points(0.0), LengthV1::points(0.0), LengthV1::points(10.0), LengthV1::points(10.0)),
            PageObjectKindV1::Line(line),
        )
    }

    #[test]
    fn distance_to_a_segment_is_measured_to_its_nearest_point() {
        assert!((distance_to_segment((5.0, 3.0), (0.0, 0.0), (10.0, 0.0)) - 3.0).abs() < 1e-9);
        // Past an end, the nearest point is the end itself.
        assert!((distance_to_segment((13.0, 4.0), (0.0, 0.0), (10.0, 0.0)) - 5.0).abs() < 1e-9);
        assert!((distance_to_segment((3.0, 4.0), (0.0, 0.0), (0.0, 0.0)) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn a_line_is_picked_near_the_line_and_not_inside_an_empty_box() {
        let objects = vec![line_object(0.0, 0.0, 100.0, 100.0)];
        assert_eq!(hit_test_objects(&objects, 50.0, 51.0).len(), 1);
        // The far corner of the diagonal's bounding box is nowhere near the line.
        assert!(hit_test_objects(&objects, 90.0, 10.0).is_empty());
    }

    #[test]
    fn line_handles_are_found_at_the_ends_and_the_end_on_top_wins() {
        let objects = vec![line_object(10.0, 10.0, 200.0, 10.0)];
        assert_eq!(line_handle_at(&objects, "line-1", 10.5, 9.5, 1.0), Some(LineEnd::Start));
        assert_eq!(line_handle_at(&objects, "line-1", 200.0, 10.0, 1.0), Some(LineEnd::End));
        // The middle of this long line has a handle, and the spots between handles have none.
        assert_eq!(line_handle_at(&objects, "line-1", 105.0, 10.0, 1.0), Some(LineEnd::Middle));
        assert_eq!(line_handle_at(&objects, "line-1", 150.0, 10.0, 1.0), None);
        let stacked = vec![line_object(50.0, 50.0, 50.0, 50.0)];
        assert_eq!(line_handle_at(&stacked, "line-1", 50.0, 50.0, 1.0), Some(LineEnd::End));
    }

    #[test]
    fn the_middle_handle_exists_only_on_lines_long_enough_on_screen() {
        let long = match line_object(0.0, 0.0, 100.0, 0.0).kind {
            PageObjectKindV1::Line(line) => line,
            _ => unreachable!(),
        };
        // 100 points at 100% zoom is 100 pixels: long enough, and the handle is at the middle.
        assert_eq!(line_middle_handle(&long, 1.0), Some((50.0, 0.0)));
        // Zoomed out, the same line is too short on screen to have one.
        assert_eq!(line_middle_handle(&long, 0.5), None);
        let objects = vec![line_object(0.0, 0.0, 100.0, 0.0)];
        assert_eq!(line_handle_at(&objects, "line-1", 50.0, 0.0, 1.0), Some(LineEnd::Middle));
        assert_eq!(line_handle_at(&objects, "line-1", 50.0, 0.0, 0.5), None);
    }
}
