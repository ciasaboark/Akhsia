use std::cell::Cell;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use crate::state::{FrameOriginV1, LengthV1, PageFrameV1};
use crate::ui::workspace::page_layout::common::layout_adapter::length_to_points;

const INCHES_PER_POINT: f64 = 1.0 / 72.0;

/// Builds reusable origin-point position and size controls for a selected page object.
pub(crate) fn build(
    frame: &PageFrameV1,
    min_size_points: f64,
    on_changed: impl Fn(PageFrameV1) + Clone + 'static,
) -> gtk::Box {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 8);
    let origin = Rc::new(Cell::new(frame.origin));
    let suppress_control_change = Rc::new(Cell::new(false));

    /*
     * Recompute the displayed origin coordinate from the top-left rectangle so
     * old top-left files and newly saved origin-aware files display the same
     * physical page placement.
     */
    let display_frame =
        PageFrameV1::from_top_left_rect_with_origin(frame.to_top_left_rect(), frame.origin);
    let x = spin_from_points(length_to_points(display_frame.x), -72_000.0);
    let y = spin_from_points(length_to_points(display_frame.y), -72_000.0);
    let width = spin_from_points(length_to_points(display_frame.width), min_size_points);
    let height = spin_from_points(length_to_points(display_frame.height), min_size_points);

    root.append(&section_label("Origin Point"));
    root.append(&two_column_labels("X Coordinate", "Y Coordinate"));
    root.append(&two_column_controls(&x, &y));

    root.append(&section_label("Size"));
    root.append(&two_column_labels("Width", "Height"));
    root.append(&two_column_controls(&width, &height));

    root.append(&section_label("Origin"));
    root.append(&origin_grid(frame.origin, {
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
    }));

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

/// Builds one numeric spin control that displays a page length in inches.
fn spin_from_points(points: f64, min_points: f64) -> gtk::SpinButton {
    let spin = gtk::SpinButton::with_range(points_to_inches(min_points), 1000.0, 0.01);
    spin.set_digits(2);
    spin.set_numeric(true);
    spin.set_value(points_to_inches(points));
    spin
}

/// Builds one section label for the geometry panel.
fn section_label(label: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(label));
    label.add_css_class("heading");
    label.set_xalign(0.0);
    label
}

/// Builds two labels for a paired row.
fn two_column_labels(left: &str, right: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&column_label(left));
    row.append(&column_label(right));
    row
}

/// Builds one pair of spin controls.
fn two_column_controls(left: &gtk::SpinButton, right: &gtk::SpinButton) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    row.append(&unit_control(left));
    row.append(&unit_control(right));
    row
}

/// Builds one column label.
fn column_label(label: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    label.add_css_class("caption");
    label
}

/// Wraps a spin control with an inch unit label.
fn unit_control(control: &gtk::SpinButton) -> gtk::Box {
    let wrapper = gtk::Box::new(gtk::Orientation::Horizontal, 4);
    wrapper.set_hexpand(true);
    control.set_hexpand(true);
    wrapper.append(control);
    let unit = gtk::Label::new(Some("in"));
    unit.add_css_class("dim-label");
    wrapper.append(&unit);
    wrapper
}

/// Builds the 3x3 origin selector.
fn origin_grid(
    active_origin: FrameOriginV1,
    on_changed: impl Fn(FrameOriginV1) + Clone + 'static,
) -> gtk::Grid {
    let grid = gtk::Grid::new();
    grid.set_row_spacing(4);
    grid.set_column_spacing(4);

    let mut first_button: Option<gtk::CheckButton> = None;
    for (index, origin) in [
        FrameOriginV1::TopLeft,
        FrameOriginV1::TopCenter,
        FrameOriginV1::TopRight,
        FrameOriginV1::CenterLeft,
        FrameOriginV1::Center,
        FrameOriginV1::CenterRight,
        FrameOriginV1::BottomLeft,
        FrameOriginV1::BottomCenter,
        FrameOriginV1::BottomRight,
    ]
    .into_iter()
    .enumerate()
    {
        let button = gtk::CheckButton::new();
        button.set_active(origin == active_origin);
        button.set_group(first_button.as_ref());
        if first_button.is_none() {
            first_button = Some(button.clone());
        }
        let on_changed = on_changed.clone();
        button.connect_toggled(move |button| {
            if button.is_active() {
                on_changed(origin);
            }
        });
        grid.attach(&button, (index % 3) as i32, (index / 3) as i32, 1, 1);
    }

    grid
}

/// Connects one geometry control to emit the full frame after any value change.
fn connect_geometry_change(
    changed: &gtk::SpinButton,
    x: &gtk::SpinButton,
    y: &gtk::SpinButton,
    width: &gtk::SpinButton,
    height: &gtk::SpinButton,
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
    changed.clone().connect_value_changed(move |_| {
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
    x: &gtk::SpinButton,
    y: &gtk::SpinButton,
    width: &gtk::SpinButton,
    height: &gtk::SpinButton,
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
