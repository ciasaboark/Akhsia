use std::cell::Cell;
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use super::origin_picker::OriginPicker;
use super::panel_rows::{centered_card_row, spin_row};
use crate::state::{FrameOriginV1, LengthV1, PageFrameV1};
use crate::ui::workspace::page_layout::common::layout_adapter::length_to_points;

const INCHES_PER_POINT: f64 = 1.0 / 72.0;

/// Builds reusable origin-point position and size controls for a selected page object.
pub(crate) fn build(
    frame: &PageFrameV1,
    min_size_points: f64,
    on_changed: impl Fn(PageFrameV1) + Clone + 'static,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 18);
    let origin = Rc::new(Cell::new(frame.origin));
    let suppress_control_change = Rc::new(Cell::new(false));

    /*
     * Recompute the displayed origin coordinate from the top-left rectangle so
     * old top-left files and newly saved origin-aware files display the same
     * physical page placement.
     */
    let display_frame =
        PageFrameV1::from_top_left_rect_with_origin(frame.to_top_left_rect(), frame.origin);
    let x = spin_from_points("X", length_to_points(display_frame.x), -72_000.0);
    let y = spin_from_points("Y", length_to_points(display_frame.y), -72_000.0);
    let width = spin_from_points("Width", length_to_points(display_frame.width), min_size_points);
    let height = spin_from_points("Height", length_to_points(display_frame.height), min_size_points);

    let position_group = adw::PreferencesGroup::builder().title("Alignment").build();
    position_group.add(&x);
    position_group.add(&y);
    root.append(&position_group);

    let size_group = adw::PreferencesGroup::builder().title("Size").build();
    size_group.add(&width);
    size_group.add(&height);
    root.append(&size_group);

    let origin_group = adw::PreferencesGroup::builder().title("Origin").build();
    origin_group.add(&centered_card_row(&origin_grid(frame.origin, {
        let x = x.clone();
        let y = y.clone();
        let width = width.clone();
        let height = height.clone();
        let origin = origin.clone();
        let suppress_control_change = suppress_control_change.clone();
        let on_changed = on_changed.clone();
        move |next_origin| {
            /*
             * Changing the stored origin must not move the object. Convert the
             * current controls to a top-left rectangle, then project that same
             * rectangle onto the newly selected origin point.
             */
            let current =
                frame_from_controls(origin.get(), &x, &y, &width, &height, min_size_points);
            let next = PageFrameV1::from_top_left_rect_with_origin(
                current.to_top_left_rect(),
                next_origin,
            );
            origin.set(next_origin);
            suppress_control_change.set(true);
            x.set_value(points_to_inches(length_to_points(next.x)));
            y.set_value(points_to_inches(length_to_points(next.y)));
            suppress_control_change.set(false);
            on_changed(next);
        }
    })));
    root.append(&origin_group);

    connect_geometry_change(
        &x,
        &x,
        &y,
        &width,
        &height,
        origin.clone(),
        suppress_control_change.clone(),
        min_size_points,
        on_changed.clone(),
    );
    connect_geometry_change(
        &y,
        &x,
        &y,
        &width,
        &height,
        origin.clone(),
        suppress_control_change.clone(),
        min_size_points,
        on_changed.clone(),
    );
    connect_geometry_change(
        &width,
        &x,
        &y,
        &width,
        &height,
        origin.clone(),
        suppress_control_change.clone(),
        min_size_points,
        on_changed.clone(),
    );
    connect_geometry_change(
        &height,
        &x,
        &y,
        &width,
        &height,
        origin,
        suppress_control_change,
        min_size_points,
        on_changed,
    );

    root
}

/// Builds one number row that displays a page length in inches.
fn spin_from_points(title: &str, points: f64, min_points: f64) -> adw::SpinRow {
    spin_row(
        &format!("{title} (in)"),
        points_to_inches(points),
        points_to_inches(min_points),
        1000.0,
        0.01,
        2,
    )
}

/// Builds the origin selector: a rectangle with a point on each corner and edge and in the middle.
fn origin_grid(
    active_origin: FrameOriginV1,
    on_changed: impl Fn(FrameOriginV1) + Clone + 'static,
) -> gtk::Box {
    let picker = OriginPicker::new(active_origin);
    picker.connect_changed(on_changed);
    picker.widget().clone()
}

/// Connects one geometry control to emit the full frame after any value change.
fn connect_geometry_change(
    changed: &adw::SpinRow,
    x: &adw::SpinRow,
    y: &adw::SpinRow,
    width: &adw::SpinRow,
    height: &adw::SpinRow,
    origin: Rc<Cell<FrameOriginV1>>,
    suppress_control_change: Rc<Cell<bool>>,
    min_size_points: f64,
    on_changed: impl Fn(PageFrameV1) + Clone + 'static,
) {
    let changed = changed.clone();
    let x = x.clone();
    let y = y.clone();
    let width = width.clone();
    let height = height.clone();
    changed.clone().connect_value_notify(move |_| {
        if suppress_control_change.get() {
            return;
        }
        on_changed(frame_from_controls(
            origin.get(),
            &x,
            &y,
            &width,
            &height,
            min_size_points,
        ));
    });
}

/// Creates a frame from the current geometry controls.
fn frame_from_controls(
    origin: FrameOriginV1,
    x: &adw::SpinRow,
    y: &adw::SpinRow,
    width: &adw::SpinRow,
    height: &adw::SpinRow,
    min_size_points: f64,
) -> PageFrameV1 {
    /*
     * The visible unit is inches, so edits made through this control persist in
     * inches rather than being rewritten as opaque point values.
     */
    PageFrameV1::new(
        origin,
        LengthV1::inches(x.value()),
        LengthV1::inches(y.value()),
        LengthV1::inches(points_to_inches(
            inches_to_points(width.value()).max(min_size_points),
        )),
        LengthV1::inches(points_to_inches(
            inches_to_points(height.value()).max(min_size_points),
        )),
    )
}

/// Converts a page-space point value into inches for display.
fn points_to_inches(points: f64) -> f64 {
    points * INCHES_PER_POINT
}

/// Converts a displayed inch value into page-space points.
fn inches_to_points(inches: f64) -> f64 {
    inches * 72.0
}
