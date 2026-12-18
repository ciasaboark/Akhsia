//! Line widget inspector controls and edit helpers.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use adw::prelude::*;
use relm4::gtk;

use crate::state::{
    EditHistory, LengthV1, LineObjectV1, PageObjectKindV1, PageObjectV1, PageUnitSystemV1,
    StrokeDashV1, length_to_points,
};
use crate::ui::blueprint::color_setting_row::AkhColorSettingRow;
use crate::ui::workspace::page_layout::editor::inspector::{build_delete_object_button, pinned_footer};
use crate::ui::workspace::page_layout::editor::panel_rows::{
    append_footer, card_column, card_row, choice_row, panel_title, spin_row,
};
use crate::ui::workspace::page_layout::editor::selection::SelectionState;
use crate::ui::workspace::page_layout::editor::{EditorViewportState, PageEditorEdit, record_page_editor_edit};

const POINTS_PER_INCH: f64 = 72.0;
const MM_PER_INCH: f64 = 25.4;

/// How lengths are shown, following the page set's measurement system.
#[derive(Clone, Copy)]
struct Units {
    /// Display units in one point.
    per_point: f64,
    label: &'static str,
}

impl Units {
    fn for_system(system: PageUnitSystemV1) -> Self {
        match system {
            PageUnitSystemV1::Metric => Self { per_point: MM_PER_INCH / POINTS_PER_INCH, label: "mm" },
            _ => Self { per_point: 1.0 / POINTS_PER_INCH, label: "in" },
        }
    }

    fn to_display(self, points: f64) -> f64 {
        points * self.per_point
    }

    fn to_points(self, display: f64) -> f64 {
        display / self.per_point
    }
}

/// Which pair of end point coordinates a control edits.
#[derive(Clone, Copy, PartialEq)]
enum Axis {
    X,
    Y,
}

impl Axis {
    fn get(self, line: &LineObjectV1) -> (f64, f64) {
        match self {
            Axis::X => (length_to_points(line.start.x), length_to_points(line.end.x)),
            Axis::Y => (length_to_points(line.start.y), length_to_points(line.end.y)),
        }
    }

    fn set(self, line: &mut LineObjectV1, start: Option<f64>, end: Option<f64>) {
        let (start_slot, end_slot) = match self {
            Axis::X => (&mut line.start.x, &mut line.end.x),
            Axis::Y => (&mut line.start.y, &mut line.end.y),
        };
        if let Some(value) = start {
            *start_slot = LengthV1::points(value);
        }
        if let Some(value) = end {
            *end_slot = LengthV1::points(value);
        }
    }
}

/// The start and end fields of one axis and the lock between them.
#[derive(Clone)]
struct AxisControls {
    axis: Axis,
    start: adw::SpinRow,
    end: adw::SpinRow,
    lock: gtk::Button,
    locked: Rc<Cell<bool>>,
}

impl AxisControls {
    fn new(axis: Axis, line: &LineObjectV1, units: Units, locked: bool) -> Self {
        let (start, end) = axis.get(line);
        let controls = Self {
            axis,
            start: coordinate_row("Start", units, units.to_display(start)),
            end: coordinate_row("End", units, units.to_display(end)),
            lock: gtk::Button::new(),
            locked: Rc::new(Cell::new(locked)),
        };
        controls.lock.add_css_class("flat");
        controls.show_lock_state();
        controls
    }

    fn show_lock_state(&self) {
        if self.locked.get() {
            self.lock.set_icon_name("state-locked-symbolic");
            self.lock.set_tooltip_text(Some("Start and end are tied together. Click to unlock."));
        } else {
            self.lock.set_icon_name("state-unlocked-symbolic");
            self.lock.set_tooltip_text(Some("Click to tie the end to the start."));
        }
    }

    /// Builds the card for this axis: its start and end, with the lock in the card's header.
    fn group(&self, title: &str) -> adw::PreferencesGroup {
        let group = adw::PreferencesGroup::builder().title(title).build();
        group.set_header_suffix(Some(&self.lock));
        group.add(&self.start);
        group.add(&self.end);
        group
    }
}

/// Builds one coordinate row in display units.
fn coordinate_row(title: &str, units: Units, value: f64) -> adw::SpinRow {
    spin_row(&format!("{title} ({})", units.label), value, -1000.0, 1000.0, 0.01, 2)
}

/// Applies one end point edit; the closure arguments are the new start and end in points.
type SetPoints = Rc<dyn Fn(Axis, Option<f64>, Option<f64>)>;

/// Connects an axis's fields and lock so a locked axis keeps its start and end equal.
fn wire_axis(
    controls: &AxisControls,
    other: &AxisControls,
    units: Units,
    suppress: Rc<Cell<bool>>,
    set_points: SetPoints,
    store_locks: Rc<dyn Fn()>,
) {
    let axis = controls.axis;
    {
        let controls = controls.clone();
        let suppress = suppress.clone();
        let set_points = set_points.clone();
        controls.clone().start.connect_value_notify(move |spin| {
            if suppress.get() {
                return;
            }
            let value = units.to_points(spin.value());
            if controls.locked.get() {
                suppress.set(true);
                controls.end.set_value(spin.value());
                suppress.set(false);
                set_points(axis, Some(value), Some(value));
            } else {
                set_points(axis, Some(value), None);
            }
        });
    }
    {
        let controls = controls.clone();
        let suppress = suppress.clone();
        let set_points = set_points.clone();
        controls.clone().end.connect_value_notify(move |spin| {
            if suppress.get() {
                return;
            }
            let value = units.to_points(spin.value());
            if controls.locked.get() {
                suppress.set(true);
                controls.start.set_value(spin.value());
                suppress.set(false);
                set_points(axis, Some(value), Some(value));
            } else {
                set_points(axis, None, Some(value));
            }
        });
    }
    {
        let controls = controls.clone();
        let other = other.clone();
        controls.clone().lock.connect_clicked(move |_| {
            if controls.locked.get() {
                controls.locked.set(false);
                controls.show_lock_state();
                store_locks();
                return;
            }
            // Locking copies the start into the end, and frees the other axis so only one is tied.
            controls.locked.set(true);
            controls.show_lock_state();
            other.locked.set(false);
            other.show_lock_state();
            store_locks();
            suppress.set(true);
            controls.end.set_value(controls.start.value());
            suppress.set(false);
            let start = units.to_points(controls.start.value());
            set_points(axis, Some(start), Some(start));
        });
    }
}

/// Builds the inspector controls for a line page object.
pub(crate) fn build_line_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    line: LineObjectV1,
    canvas: gtk::DrawingArea,
) {
    let units = Units::for_system(state.borrow().page_setup.unit_system);

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = card_column();
    scroller.set_child(Some(&root));
    root.append(&panel_title("Line"));

    // A horizontal line is the usual case, so the Y pair starts tied together. The editor canvas
    // reads the same lock state, so dragging the line's end handles follows the locks.
    let (x_locked, y_locked) = axis_locks_for(&state.borrow(), &object_id, &line);
    let x_controls = AxisControls::new(Axis::X, &line, units, x_locked);
    let y_controls = AxisControls::new(Axis::Y, &line, units, y_locked);
    let store_locks: Rc<dyn Fn()> = {
        let state = state.clone();
        let object_id = object_id.clone();
        let (x_lock, y_lock) = (x_controls.locked.clone(), y_controls.locked.clone());
        Rc::new(move || {
            state.borrow_mut().line_axis_locks.insert(object_id.clone(), (x_lock.get(), y_lock.get()));
        })
    };
    store_locks();

    let set_points: SetPoints = {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        Rc::new(move |axis, start, end| {
            update_line_object(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |line| axis.set(line, start, end),
            );
            canvas.queue_draw();
        })
    };
    let suppress = Rc::new(Cell::new(false));
    wire_axis(&x_controls, &y_controls, units, suppress.clone(), set_points.clone(), store_locks.clone());
    wire_axis(&y_controls, &x_controls, units, suppress, set_points, store_locks);

    root.append(&x_controls.group("X Coordinates"));
    root.append(&y_controls.group("Y Coordinates"));

    append_stroke_controls(
        &root,
        &line,
        units,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        canvas.clone(),
    );

    content.append(&scroller);
    let footer = pinned_footer();
    footer.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    append_footer(&content, &footer);
    host.append(&content);
}

/// Appends the color, width, style and dash size controls for a line.
fn append_stroke_controls(
    root: &gtk::Box,
    line: &LineObjectV1,
    units: Units,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
) {
    let stroke = &line.stroke;
    let edit = {
        let canvas = canvas.clone();
        Rc::new(move |change: Box<dyn FnOnce(&mut LineObjectV1)>| {
            update_line_object(&objects, &history, &history_changed, &objects_changed, &object_id, change);
            canvas.queue_draw();
        })
    };

    let group = adw::PreferencesGroup::builder().title("Stroke").build();

    let color = AkhColorSettingRow::configured("Line color", true, false, Some(&stroke.color));
    {
        let edit = edit.clone();
        color.connect_hex_changed(move |value| {
            if let Some(value) = value {
                edit(Box::new(move |line| line.stroke.color = value));
            }
        });
    }
    group.add(&card_row(&color));

    let width = spin_row("Width (pt)", length_to_points(stroke.width), 0.25, 48.0, 0.25, 2);
    {
        let edit = edit.clone();
        width.connect_value_notify(move |row| {
            let value = row.value();
            edit(Box::new(move |line| line.stroke.width = LengthV1::points(value)));
        });
    }
    group.add(&width);

    let style = choice_row(
        "Style",
        &["Solid", "Dashed", "Dotted"],
        match stroke.dash {
            StrokeDashV1::Solid => 0,
            StrokeDashV1::Dashed => 1,
            StrokeDashV1::Dotted => 2,
        },
    );
    group.add(&style);

    let shown_dash = stroke
        .dash_length
        .map(length_to_points)
        .unwrap_or(length_to_points(stroke.width) * 4.0);
    let dash = spin_row(
        &format!("Dash size ({})", units.label),
        units.to_display(shown_dash),
        0.01,
        100.0,
        0.01,
        2,
    );
    {
        let edit = edit.clone();
        dash.connect_value_notify(move |row| {
            let value = units.to_points(row.value());
            edit(Box::new(move |line| line.stroke.dash_length = Some(LengthV1::points(value))));
        });
    }
    dash.set_visible(stroke.dash == StrokeDashV1::Dashed);
    group.add(&dash);

    style.connect_selected_notify(move |row| {
        let next = match row.selected() {
            1 => StrokeDashV1::Dashed,
            2 => StrokeDashV1::Dotted,
            _ => StrokeDashV1::Solid,
        };
        dash.set_visible(next == StrokeDashV1::Dashed);
        edit(Box::new(move |line| line.stroke.dash = next));
    });
    root.append(&group);
}

/// Applies one line edit and records it for undo when a value changed.
pub(crate) fn update_line_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut LineObjectV1),
{
    let edit = {
        let mut objects = objects.borrow_mut();
        let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
            return;
        };
        let page_id = object.page_id.clone();
        let PageObjectKindV1::Line(line) = &mut object.kind else {
            return;
        };
        let before = line.clone();
        update(line);
        (before != *line).then(|| (page_id, before, line.clone()))
    };
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateLine {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Replaces the line payload for one object when it is still a line.
pub(crate) fn set_line_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    line: LineObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::Line(saved_line) = &mut object.kind {
        *saved_line = line;
    }
}

/// Returns which axes of a line start out locked: the Y pair for a horizontal line, the X pair
/// for a vertical one, and neither for a diagonal.
pub(crate) fn default_axis_locks(line: &LineObjectV1) -> (bool, bool) {
    let y_equal = Axis::Y.get(line).0 == Axis::Y.get(line).1;
    let x_equal = Axis::X.get(line).0 == Axis::X.get(line).1;
    (x_equal && !y_equal, y_equal)
}

/// Returns the locked axes of a line: what the panel last set, or what its shape suggests.
pub(crate) fn axis_locks_for(state: &EditorViewportState, object_id: &str, line: &LineObjectV1) -> (bool, bool) {
    state.line_axis_locks.get(object_id).copied().unwrap_or_else(|| default_axis_locks(line))
}

/// Moves one end of a line while it is being dragged, without recording an edit.
pub(crate) fn set_line_end_live(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    end: crate::ui::workspace::page_layout::editor::interaction::LineEnd,
    (x, y): (f64, f64),
) {
    use crate::ui::workspace::page_layout::editor::interaction::LineEnd;
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else { return };
    if let PageObjectKindV1::Line(line) = &mut object.kind {
        let point = match end {
            LineEnd::Start => &mut line.start,
            LineEnd::End => &mut line.end,
            // The middle handle moves the whole line, which is not one end.
            LineEnd::Middle => return,
        };
        point.x = LengthV1::points(x);
        point.y = LengthV1::points(y);
    }
}
