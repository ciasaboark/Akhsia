use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::column_drag::{
    CellHandleKind, ColumnDropIndicator, ResizeKind, ResizeState, SelectedCells, cell_handle_at, column_at,
    column_spans, in_header_band, move_column_to, table_geometry,
};
use super::{PAN_KEY_STEP_PX, ZOOM_STEP, object_frame, object_page_id};
use crate::state::{
    EditHistory, FrameOriginV1, PageFrameV1, PageObjectKindV1, PageObjectV1, ReportAssetsV1,
    ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::editor::inspector;
use crate::ui::workspace::page_layout::editor::interaction::{
    LineEnd, PointRect, cursor_names_for_drag_mode, line_handle_at, snap_line_point, rect_contains_point, drag_snap_point_for_rect, rect_from_points,
    rect_to_points, select_object_at, selected_object_drag_mode, selected_object_interaction,
    set_cursor_from_names, set_pan_cursor, snap_drag_rect, transformed_drag_rect,
    update_object_frame_from_drag,
};
use crate::ui::workspace::page_layout::editor::selection::{SelectionState, SelectionTargetV1};
use crate::ui::workspace::page_layout::editor::{
    EditorBehaviorState, EditorViewportState, ObjectDragMode, PageEditorEdit,
    record_page_editor_edit,
};

/// Describes which input control scheme is active for the editor.
///
/// This is the seam where future touch, trackpad, and mouse-specific control
/// behavior can be swapped without changing the editor shell wiring again.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) enum EditorInputProfile {
    /// The current desktop mouse-and-keyboard control path.
    #[default]
    MouseKeyboard,
    /// A future touch-oriented control path.
    Touchscreen,
    /// A future multi-touch trackpad-oriented control path.
    Trackpad,
}

/// Installs the active input handlers for the editor control profile.
pub(crate) fn install_editor_input_handlers(
    profile: EditorInputProfile,
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
) {
    match profile {
        EditorInputProfile::MouseKeyboard
        | EditorInputProfile::Touchscreen
        | EditorInputProfile::Trackpad => install_mouse_keyboard_input_handlers(
            area,
            state,
            behavior_state,
            objects,
            selection_state,
            assets,
            attachments,
            report_file_path,
            assets_changed,
            attachments_changed,
            history,
            history_changed,
            objects_changed,
            refresh_views,
        ),
    }
}

/// Installs the current mouse-and-keyboard gesture handlers.
fn install_mouse_keyboard_input_handlers(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
) {
    let primary_drag_suppressed_click = Rc::new(Cell::new(false));
    install_primary_selection(
        area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_views.clone(),
        primary_drag_suppressed_click.clone(),
    );
    install_primary_object_drag(
        area,
        state.clone(),
        behavior_state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_views.clone(),
        primary_drag_suppressed_click,
    );
    install_hover_cursor(&area, state.clone(), objects.clone());
    install_wheel_zoom(&area, state.clone());
    install_keyboard_navigation(
        &area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        assets.clone(),
        attachments.clone(),
        report_file_path.clone(),
        assets_changed.clone(),
        attachments_changed.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_views.clone(),
    );
    install_right_button_pan(&area, state.clone());
}

/// Installs primary-click object selection on the editor canvas.
fn install_primary_selection(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionState>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
    suppressed_by_drag: Rc<Cell<bool>>,
) {
    let click = gtk::GestureClick::new();
    click.set_button(gtk::gdk::BUTTON_PRIMARY);
    let area_for_click = area.clone();
    click.connect_released(move |gesture, presses, x, y| {
        if suppressed_by_drag.replace(false) {
            return;
        }
        if let Some(widget) = gesture.widget() {
            let _ = widget.grab_focus();
        }
        // A click on a selected cell's resize handle never changes the selection; a double
        // click on one fits the column or header to its content.
        if on_selected_cell_handle(&state, &objects.borrow(), x, y) {
            if presses >= 2 {
                autosize_at_handle(&state, &objects, &history, &history_changed, &objects_changed, x, y);
                refresh_views();
                area_for_click.queue_draw();
            }
            return;
        }
        // Inside the already-selected table, a click selects a header cell or a column.
        let extend = gesture
            .current_event_state()
            .intersects(gtk::gdk::ModifierType::CONTROL_MASK | gtk::gdk::ModifierType::SHIFT_MASK);
        if let Some(target) = table_cell_target(&state, &objects.borrow(), x, y) {
            // A double click on a header cell goes straight to the Header Text field, with its
            // text selected, so the header can be retyped at once.
            let edit_header = presses >= 2
                && !extend
                && matches!(&target, SelectionTargetV1::SubComponent { component_id, .. } if component_id.starts_with("header:"));
            if edit_header {
                crate::ui::workspace::page_layout::editor::widgets::query_table::inspector::request_header_text_focus();
            }
            let mut selection = selection_state.borrow_mut();
            if extend {
                selection.toggle(target);
            } else {
                selection.replace(target);
            }
            drop(selection);
            refresh_views();
            // Rebuilding the inspector can move focus; keep it on the canvas so shortcuts work,
            // except when the header text field is meant to have it.
            if !edit_header {
                area_for_click.grab_focus();
            }
            area_for_click.queue_draw();
            return;
        }
        let selected_object_id = select_object_at(&state, &objects.borrow(), x, y);
        if let Some(selected_object_id) = selected_object_id.clone() {
            selection_state
                .borrow_mut()
                .replace(SelectionTargetV1::Widget {
                    widget_id: selected_object_id.clone(),
                });
            state.borrow_mut().selected_object_id = Some(selected_object_id);
        } else {
            selection_state.borrow_mut().clear();
        }
        let _ = (
            &history,
            &history_changed,
            &objects_changed,
            &area_for_click,
        );
        refresh_views();
        area_for_click.queue_draw();
    });
    area.add_controller(click);
}

/// Ctrl+A inside a selected table: cycles headers, columns and both. Returns false otherwise.
fn select_all_table_cells(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    selection_state: &Rc<RefCell<SelectionState>>,
) -> bool {
    use super::column_drag::{CellGroups, next_select_all};
    let Some(object_id) = state.borrow().selected_object_id.clone() else {
        return false;
    };
    let Some(table) = objects.iter().find(|object| object.id == object_id).and_then(|object| match &object.kind {
        crate::state::PageObjectKindV1::QueryTable(table) => Some(table),
        _ => None,
    }) else {
        return false;
    };
    let visible: Vec<usize> = table
        .table
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| column.visible)
        .map(|(index, _)| index)
        .collect();
    if visible.is_empty() {
        return false;
    }
    let (headers, bodies) = {
        let cells = state.borrow().selected_cells.clone();
        cells.map_or((Vec::new(), Vec::new()), |cells| (cells.headers, cells.bodies))
    };
    let covers = |selected: &Vec<usize>| visible.iter().all(|index| selected.contains(index));
    let exact = match (covers(&headers), covers(&bodies), headers.is_empty(), bodies.is_empty()) {
        (true, false, _, true) => Some(CellGroups::Headers),
        (false, true, true, _) => Some(CellGroups::Columns),
        (true, true, _, _) => Some(CellGroups::Both),
        _ => None,
    };
    let last = state.borrow().last_select_all;
    let (mode, reverse) = next_select_all(exact, last, (!headers.is_empty(), !bodies.is_empty()));
    state.borrow_mut().last_select_all = Some((mode, reverse));
    let target = |group: &str, index: usize| SelectionTargetV1::SubComponent {
        widget_id: object_id.clone(),
        component_id: format!("{group}:{index}"),
    };
    let mut targets = Vec::new();
    if matches!(mode, CellGroups::Headers | CellGroups::Both) {
        targets.extend(visible.iter().map(|index| target("header", *index)));
    }
    if matches!(mode, CellGroups::Columns | CellGroups::Both) {
        targets.extend(visible.iter().map(|index| target("column", *index)));
    }
    selection_state.borrow_mut().replace_many(targets);
    true
}

/// Returns true when a screen point is on a resize handle of the selected cells.
fn on_selected_cell_handle(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    screen_x: f64,
    screen_y: f64,
) -> bool {
    let viewport = state.borrow();
    let Some(cells) = viewport.selected_cells.as_ref() else {
        return false;
    };
    let (page_index, local_x, local_y) = viewport.screen_to_page_index(screen_x, screen_y);
    objects
        .iter()
        .find(|object| object.id == cells.object_id)
        .and_then(|object| cell_handle_at(object, cells, page_index, local_x, local_y, viewport.zoom))
        .is_some()
}

/// Fits the column or header row under the handle at a screen point to its content.
fn autosize_at_handle(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    screen_x: f64,
    screen_y: f64,
) {
    use crate::ui::workspace::page_layout::renderer::cairo_draw::{
        measure_column_fit_width, measure_header_fit_height, measure_row_fit_height,
    };
    let (cells, hit, query_result) = {
        let viewport = state.borrow();
        let Some(cells) = viewport.selected_cells.clone() else {
            return;
        };
        let (page_index, local_x, local_y) = viewport.screen_to_page_index(screen_x, screen_y);
        let hit = objects
            .borrow()
            .iter()
            .find(|object| object.id == cells.object_id)
            .and_then(|object| cell_handle_at(object, &cells, page_index, local_x, local_y, viewport.zoom));
        let Some(hit) = hit else {
            return;
        };
        (cells, hit, viewport.query_result.clone())
    };
    let Some((table_width, table_height)) = objects
        .borrow()
        .iter()
        .find(|object| object.id == cells.object_id)
        .map(|object| {
            let rect = object.top_left_rect();
            (crate::state::length_to_points(rect.width), crate::state::length_to_points(rect.height))
        })
    else {
        return;
    };
    crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame(
        objects,
        history,
        history_changed,
        objects_changed,
        &cells.object_id,
        |table| match hit.kind {
            CellHandleKind::Bottom => {
                table.table.header_height = measure_header_fit_height(table, table_height);
            }
            CellHandleKind::RowBottom => {
                let bound = crate::ui::workspace::page_layout::common::layout_adapter::available_queries()
                    .iter()
                    .find(|query| Some(query.uuid) == table.query_uuid())
                    .and_then(|query| query.result.clone());
                table.table.row_height =
                    measure_row_fit_height(table, table_height, bound.as_deref().or(query_result.as_deref()));
            }
            CellHandleKind::Right | CellHandleKind::Left => {
                // Measure against the query this table is bound to.
                let bound = crate::ui::workspace::page_layout::common::layout_adapter::available_queries()
                    .iter()
                    .find(|query| Some(query.uuid) == table.query_uuid())
                    .and_then(|query| query.result.clone());
                let width = measure_column_fit_width(
                    table,
                    table_width,
                    hit.column_index,
                    bound.as_deref().or(query_result.as_deref()),
                );
                if let Some(column) = table.table.columns.get_mut(hit.column_index) {
                    column.width = width;
                }
            }
        },
    );
}

/// Returns the header cell or column of the selected table under a screen point, if any.
///
/// Only a table that is already selected (as a whole or by cells) offers sub-components, so the
/// first click on a table always selects the entire widget.
fn table_cell_target(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    screen_x: f64,
    screen_y: f64,
) -> Option<SelectionTargetV1> {
    let (selected_id, page_index, local_x, local_y) = {
        let viewport = state.borrow();
        let selected_id = viewport.selected_object_id.clone()?;
        let (page_index, local_x, local_y) = viewport.screen_to_page_index(screen_x, screen_y);
        (selected_id, page_index, local_x, local_y)
    };
    let object = objects.iter().find(|object| object.id == selected_id)?;
    let (table_x, table_y, table_width, table) = table_geometry(object)?;
    let height = crate::state::length_to_points(object.top_left_rect().height);
    // Anything on top of the table keeps the usual widget selection.
    if local_y < table_y || local_y > table_y + height {
        return None;
    }
    let hit = column_at(table_x, table_width, table, page_index, local_x)?;
    let group = if in_header_band(table_y, local_y, table.table.header_height) { "header" } else { "column" };
    Some(SelectionTargetV1::SubComponent {
        widget_id: selected_id,
        component_id: format!("{group}:{}", hit.column_index),
    })
}

/// Installs primary-button dragging for moving or resizing the selected object.
fn install_primary_object_drag(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<
        RefCell<crate::ui::workspace::page_layout::editor::selection::SelectionState>,
    >,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
    suppressed_click: Rc<Cell<bool>>,
) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_PRIMARY);
    let drag_state: Rc<RefCell<Option<ObjectDragState>>> = Rc::new(RefCell::new(None));
    // Set while one end of a line is being dragged.
    let line_drag: Rc<RefCell<Option<LineDragState>>> = Rc::new(RefCell::new(None));
    // Set while a table header cell is being dragged to a new column position.
    let column_drag: Rc<RefCell<Option<ColumnDragState>>> = Rc::new(RefCell::new(None));

    {
        let state = state.clone();
        let objects = objects.clone();
        let drag_state = drag_state.clone();
        let line_drag = line_drag.clone();
        let column_drag = column_drag.clone();
        let escape_installed = Rc::new(Cell::new(false));
        let area_for_escape = area.clone();
        let objects_for_escape = objects.clone();
        drag.connect_drag_begin(move |gesture, x, y| {
            column_drag.replace(None);
            if let Some(widget) = gesture.widget() {
                let _ = widget.grab_focus();
                // Escape cancels a column drag. It is caught at the window in the capture phase,
                // because other handlers on the canvas or window would otherwise take the key.
                if !escape_installed.get()
                    && let Some(root) = widget.root()
                {
                    escape_installed.set(true);
                    let keys = gtk::EventControllerKey::new();
                    keys.set_propagation_phase(gtk::PropagationPhase::Capture);
                    let column_drag = column_drag.clone();
                    let state = state.clone();
                    let area = area_for_escape.clone();
                    let objects_for_escape = objects_for_escape.clone();
                    keys.connect_key_pressed(move |_, key, _, _| {
                        if key == gtk::gdk::Key::Escape && column_drag.borrow().is_some() {
                            if let Some(active) = column_drag.replace(None)
                                && let Some(resize) = active.resize
                            {
                                // Put back the sizes the live resize changed.
                                crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame_without_recording(
                                    &objects_for_escape,
                                    &active.object_id,
                                    |table| resize.write(table, false),
                                );
                            }
                            {
                                let mut viewport = state.borrow_mut();
                                viewport.column_drop = None;
                                viewport.column_ghost = None;
                            }
                            area.queue_draw();
                            return gtk::glib::Propagation::Stop;
                        }
                        gtk::glib::Propagation::Proceed
                    });
                    if let Some(window) = root.dynamic_cast_ref::<gtk::Widget>() {
                        window.add_controller(keys);
                    }
                }
            }
            state.borrow_mut().drag_snap_point = None;
            let viewport = state.borrow();
            let (page_x, page_y) = viewport.screen_to_page(x, y);
            let zoom = viewport.zoom;
            let selected_object_id = viewport.selected_object_id.clone();
            drop(viewport);

            let Some(selected_object_id) = selected_object_id else {
                drag_state.replace(None);
                return;
            };
            let objects = objects.borrow();
            let Some(object) = objects
                .iter()
                .find(|object| object.id == selected_object_id)
            else {
                drag_state.replace(None);
                return;
            };
            line_drag.replace(None);
            // A locked widget cannot be moved, resized, or have its columns dragged.
            if object.locked {
                drag_state.replace(None);
                return;
            }
            // A line is dragged by its end handles only; there is no box to move or resize.
            if let PageObjectKindV1::Line(line) = &object.kind {
                drag_state.replace(None);
                if let Some(end) = line_handle_at(&objects, &object.id, page_x, page_y, zoom) {
                    line_drag.replace(Some(LineDragState {
                        object_id: object.id.clone(),
                        end,
                        original: line.clone(),
                    }));
                }
                return;
            }
            let rect = rect_to_points(&object.top_left_rect());
            let cells = state
                .borrow()
                .selected_cells
                .clone()
                .filter(|cells| cells.object_id == object.id);
            // With cells selected, the whole-widget resize handles are hidden, so only moving applies.
            let mode = if cells.is_some() {
                rect_contains_point(&rect, page_x, page_y).then_some(ObjectDragMode::Move)
            } else {
                selected_object_drag_mode(&rect, page_x, page_y, zoom)
            };
            if let Some(cells) = cells
                && let Some((table_x, table_y, table_width, table)) = table_geometry(object)
            {
                let (page_index, local_x, local_y) = state.borrow().screen_to_page_index(x, y);
                let height = crate::state::length_to_points(object.top_left_rect().height);
                let usable = table_width
                    - crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&table.table).fixed;
                let begin = |resize: Option<ResizeState>, source_index: usize| {
                    column_drag.replace(Some(ColumnDragState {
                        object_id: object.id.clone(),
                        source_index,
                        start: (x, y),
                        target: None,
                        resize,
                        grab: None,
                    }));
                    drag_state.replace(None);
                };
                if let Some(hit) = cell_handle_at(object, &cells, page_index, local_x, local_y, zoom) {
                    let spans = column_spans(table_x, table_width, table, page_index);
                    let position = spans.iter().position(|span| span.column_index == hit.column_index);
                    let width_of = |index: usize| table.table.columns.get(index).map_or(0.0, |column| column.width);
                    let (kind, original, neighbor_original) = match hit.kind {
                        CellHandleKind::Right => (ResizeKind::Right, width_of(hit.column_index), 0.0),
                        CellHandleKind::Left => {
                            let neighbor = position
                                .and_then(|position| position.checked_sub(1))
                                .map(|previous| spans[previous].column_index);
                            match neighbor {
                                Some(neighbor) => (ResizeKind::Left { neighbor }, width_of(hit.column_index), width_of(neighbor)),
                                None => return,
                            }
                        }
                        CellHandleKind::Bottom => (ResizeKind::HeaderHeight, table.table.header_height, 0.0),
                        CellHandleKind::RowBottom => (ResizeKind::RowHeight, table.table.row_height, 0.0),
                    };
                    begin(
                        Some(ResizeState {
                            kind,
                            column: hit.column_index,
                            original,
                            neighbor_original,
                            zoom,
                            usable_width: usable,
                            max_header: if matches!(kind, ResizeKind::RowHeight) {
                                (height - table.table.header_height - crate::ui::workspace::page_layout::common::query_table::QUERY_TABLE_FOOTER_HEIGHT_POINTS)
                                    .max(crate::ui::workspace::page_layout::common::query_table::MIN_ROW_HEIGHT_POINTS)
                            } else {
                                crate::ui::workspace::page_layout::renderer::cairo_draw::max_header_height(height)
                            },
                            latest: original,
                            neighbor_latest: neighbor_original,
                        }),
                        hit.column_index,
                    );
                    return;
                }
                // Dragging a selected header cell moves its column.
                if !cells.headers.is_empty()
                    && in_header_band(table_y, local_y, table.table.header_height)
                    && let Some(hit) = column_at(table_x, table_width, table, page_index, local_x)
                    && cells.headers.contains(&hit.column_index)
                {
                    begin(None, hit.column_index);
                    if let Some(active) = column_drag.borrow_mut().as_mut() {
                        active.grab = Some((page_index, hit.left, hit.right, local_x - hit.left));
                    }
                    return;
                }
            }
            drag_state.replace(mode.map(|mode| ObjectDragState {
                object_id: object.id.clone(),
                mode,
                origin: object.frame.origin,
                original_rect: rect,
            }));
        });
    }

    {
        let state = state.clone();
        let objects = objects.clone();
        let behavior_state = behavior_state.clone();
        let drag_state = drag_state.clone();
        let area_for_drag = area.clone();
        let suppressed_click = suppressed_click.clone();
        let column_drag = column_drag.clone();
        let line_drag = line_drag.clone();
        drag.connect_drag_update(move |gesture, offset_x, offset_y| {
            // Dragging one end of a line.
            let line_active = line_drag.borrow().clone();
            if let Some(active) = line_active {
                if offset_x.hypot(offset_y) > 2.0 {
                    suppressed_click.set(true);
                }
                let (zoom, page_setup) = {
                    let snapshot = state.borrow();
                    (snapshot.zoom, snapshot.page_setup.clone())
                };
                let locks = crate::ui::workspace::page_layout::editor::widgets::line::axis_locks_for(
                    &state.borrow(),
                    &active.object_id,
                    &active.original,
                );
                // A locked axis keeps both ends level with each other, so the handle cannot move on it.
                let (mut can_x, mut can_y) = (!locks.0, !locks.1);
                let (offset_x, offset_y) = (offset_x / zoom, offset_y / zoom);
                // Holding Ctrl keeps the drag straight, along whichever open axis it is closer to.
                if gesture.current_event_state().contains(gtk::gdk::ModifierType::CONTROL_MASK) && can_x && can_y {
                    if offset_x.abs() >= offset_y.abs() {
                        can_y = false;
                    } else {
                        can_x = false;
                    }
                }
                let original = &active.original;
                let point = |x, y| (crate::state::length_to_points(x), crate::state::length_to_points(y));
                let (start, end) = (point(original.start.x, original.start.y), point(original.end.x, original.end.y));
                let origin = match active.end {
                    LineEnd::Start => start,
                    LineEnd::End => end,
                    LineEnd::Middle => ((start.0 + end.0) / 2.0, (start.1 + end.1) / 2.0),
                };
                if active.end == LineEnd::Middle {
                    // The whole line moves. The axis locks tie the ends to each other, and moving
                    // both together keeps them tied, so they do not hold the middle back.
                    let (mut move_x, mut move_y) = (true, true);
                    if gesture.current_event_state().contains(gtk::gdk::ModifierType::CONTROL_MASK) {
                        if offset_x.abs() >= offset_y.abs() {
                            move_y = false;
                        } else {
                            move_x = false;
                        }
                    }
                    let mut next = (
                        origin.0 + if move_x { offset_x } else { 0.0 },
                        origin.1 + if move_y { offset_y } else { 0.0 },
                    );
                    let snapped = snap_line_point(&objects.borrow(), &active.object_id, &page_setup, next, &behavior_state.borrow());
                    if move_x {
                        next.0 = snapped.0;
                    }
                    if move_y {
                        next.1 = snapped.1;
                    }
                    let delta = (next.0 - origin.0, next.1 - origin.1);
                    crate::ui::workspace::page_layout::editor::widgets::line::set_line_end_live(
                        &objects,
                        &active.object_id,
                        LineEnd::Start,
                        (start.0 + delta.0, start.1 + delta.1),
                    );
                    crate::ui::workspace::page_layout::editor::widgets::line::set_line_end_live(
                        &objects,
                        &active.object_id,
                        LineEnd::End,
                        (end.0 + delta.0, end.1 + delta.1),
                    );
                    state.borrow_mut().drag_snap_point = Some(next);
                    area_for_drag.queue_draw();
                    return;
                }
                let mut next = (
                    origin.0 + if can_x { offset_x } else { 0.0 },
                    origin.1 + if can_y { offset_y } else { 0.0 },
                );
                let snapped = snap_line_point(&objects.borrow(), &active.object_id, &page_setup, next, &behavior_state.borrow());
                if can_x {
                    next.0 = snapped.0;
                }
                if can_y {
                    next.1 = snapped.1;
                }
                crate::ui::workspace::page_layout::editor::widgets::line::set_line_end_live(
                    &objects,
                    &active.object_id,
                    active.end,
                    next,
                );
                state.borrow_mut().drag_snap_point = Some(next);
                area_for_drag.queue_draw();
                return;
            }
            if let Some(active) = column_drag.borrow_mut().as_mut() {
                if offset_x.hypot(offset_y) > 2.0 {
                    suppressed_click.set(true);
                }
                if let Some(resize) = active.resize.as_mut() {
                    // Resizing applies live; the edit is recorded once on release.
                    resize.drag_to(offset_x, offset_y);
                    let snapshot = *resize;
                    crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame_without_recording(
                        &objects,
                        &active.object_id,
                        |table| snapshot.write(table, true),
                    );
                    area_for_drag.queue_draw();
                    return;
                }
                let (x, y) = (active.start.0 + offset_x, active.start.1 + offset_y);
                let (page_index, local_x, _) = state.borrow().screen_to_page_index(x, y);
                let objects = objects.borrow();
                let target = objects
                    .iter()
                    .find(|object| object.id == active.object_id)
                    .and_then(|object| {
                        let (table_x, table_y, table_width, table) = table_geometry(object)?;
                        let hit = column_at(table_x, table_width, table, page_index, local_x)?;
                        let after = local_x > (hit.left + hit.right) / 2.0;
                        let indicator = ColumnDropIndicator {
                            page_index,
                            x: if after { hit.right } else { hit.left },
                            y: table_y,
                            // The line runs the full height of the divider, as tall as the column.
                            height: {
                                let queries = crate::ui::workspace::page_layout::common::layout_adapter::available_queries();
                                let result = queries
                                    .iter()
                                    .find(|query| Some(query.uuid) == table.query_uuid())
                                    .and_then(|query| query.result.clone());
                                let table_height = crate::state::length_to_points(object.top_left_rect().height);
                                crate::ui::workspace::page_layout::editor::column_drag::ghost_height(
                                    table,
                                    table_height,
                                    crate::ui::workspace::page_layout::editor::column_drag::rows_on_page(
                                        table,
                                        table_width,
                                        table_height,
                                        result.as_deref(),
                                        page_index,
                                    ),
                                )
                            },
                        };
                        Some((hit.column_index, after, indicator))
                    });
                active.target = target.map(|(index, after, _)| (index, after));
                let ghost = active.grab.map(|(source_page, source_left, source_right, grab)| {
                    crate::ui::workspace::page_layout::editor::column_drag::ColumnGhost {
                        object_id: active.object_id.clone(),
                        source_page,
                        source_left,
                        source_right,
                        page_index,
                        left: local_x - grab,
                    }
                });
                {
                    let mut viewport = state.borrow_mut();
                    viewport.column_drop = target.map(|(_, _, indicator)| indicator);
                    viewport.column_ghost = ghost;
                }
                area_for_drag.queue_draw();
                return;
            }
            let Some(drag) = drag_state.borrow().clone() else {
                return;
            };
            if offset_x.hypot(offset_y) > 2.0 {
                suppressed_click.set(true);
            }
            let selected_object_id = state.borrow().selected_object_id.clone();
            let Some(selected_object_id) = selected_object_id else {
                return;
            };
            let (zoom, page_setup) = {
                let state_snapshot = state.borrow();
                (state_snapshot.zoom, state_snapshot.page_setup.clone())
            };
            let dx = offset_x / zoom;
            let dy = offset_y / zoom;
            let next_rect = transformed_drag_rect(drag.mode, &drag.original_rect, dx, dy);
            let behavior_snapshot = behavior_state.borrow();
            let snapped_rect = snap_drag_rect(
                &objects.borrow(),
                &selected_object_id,
                &page_setup,
                drag.mode,
                drag.origin,
                &next_rect,
                &behavior_snapshot,
            );
            let drag_snap_point = drag_snap_point_for_rect(drag.mode, drag.origin, &snapped_rect);
            drop(behavior_snapshot);
            state.borrow_mut().drag_snap_point = Some(drag_snap_point);
            update_object_frame_from_drag(&objects, &selected_object_id, &snapped_rect);
            area_for_drag.queue_draw();
        });
    }

    {
        let state = state.clone();
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let area_for_drag_end = area.clone();
        let drag_state = drag_state.clone();
        let column_drag = column_drag.clone();
        let line_drag = line_drag.clone();
        drag.connect_drag_end(move |_, _, _| {
            if let Some(active) = line_drag.replace(None) {
                state.borrow_mut().drag_snap_point = None;
                let after = objects
                    .borrow()
                    .iter()
                    .find(|object| object.id == active.object_id)
                    .and_then(|object| match &object.kind {
                        PageObjectKindV1::Line(line) => Some(line.clone()),
                        _ => None,
                    });
                let page_id = object_page_id(&objects.borrow(), &active.object_id);
                if let (Some(after), Some(page_id)) = (after, page_id)
                    && after != active.original
                {
                    record_page_editor_edit(
                        &history,
                        &history_changed,
                        PageEditorEdit::UpdateLine {
                            page_id,
                            object_id: active.object_id,
                            before: active.original,
                            after,
                        },
                    );
                    objects_changed();
                    // The line panel shows the new coordinates.
                    refresh_views();
                }
                area_for_drag_end.queue_draw();
                return;
            }
            if let Some(active) = column_drag.replace(None) {
                {
                    let mut viewport = state.borrow_mut();
                    viewport.column_drop = None;
                    viewport.column_ghost = None;
                }
                if let Some(resize) = active.resize {
                    use crate::ui::workspace::page_layout::editor::widgets::query_table::child::{
                        update_query_table_frame, update_query_table_frame_without_recording,
                    };
                    // Put the original sizes back silently, then apply the final ones as one recorded edit.
                    update_query_table_frame_without_recording(&objects, &active.object_id, |table| {
                        resize.write(table, false)
                    });
                    update_query_table_frame(
                        &objects,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &active.object_id,
                        |table| resize.write(table, true),
                    );
                    refresh_views();
                    area_for_drag_end.queue_draw();
                    return;
                }
                if let Some((target, after)) = active.target {
                    crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame(
                        &objects,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &active.object_id,
                        |table| move_column_to(&mut table.table.columns, active.source_index, target, after),
                    );
                    refresh_views();
                }
                area_for_drag_end.queue_draw();
                return;
            }
            let Some(drag) = drag_state.replace(None) else {
                return;
            };
            state.borrow_mut().drag_snap_point = None;
            let Some(before) = object_frame(&objects.borrow(), &drag.object_id).map(|frame| {
                PageFrameV1::from_top_left_rect_with_origin(
                    rect_from_points(&drag.original_rect),
                    frame.origin,
                )
            }) else {
                return;
            };
            let Some(after) = object_frame(&objects.borrow(), &drag.object_id) else {
                return;
            };
            let Some(page_id) = object_page_id(&objects.borrow(), &drag.object_id) else {
                return;
            };
            if before != after {
                record_page_editor_edit(
                    &history,
                    &history_changed,
                    PageEditorEdit::UpdateObjectFrame {
                        page_id,
                        object_id: drag.object_id,
                        before,
                        after,
                    },
                );
                objects_changed();
                let _ = (
                    &selection_state,
                    &state,
                    &objects,
                    &history,
                    &area_for_drag_end,
                );
                refresh_views();
            }
        });
    }

    area.add_controller(drag);
}

/// Installs hover cursor changes over selected-object interiors and resize handles.
fn install_hover_cursor(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
) {
    let motion = gtk::EventControllerMotion::new();
    motion.connect_motion({
        let state = state.clone();
        let objects = objects.clone();
        move |controller, x, y| {
            let Some(widget) = controller.widget() else {
                return;
            };
            let viewport = state.borrow();
            let (page_x, page_y) = viewport.screen_to_page(x, y);
            let zoom = viewport.zoom;
            let selected_object_id = viewport.selected_object_id.clone();
            // Resize handles on selected header cells and columns get resize cursors.
            let handle_cursor = viewport.selected_cells.as_ref().and_then(|cells| {
                let (page_index, local_x, local_y) = viewport.screen_to_page_index(x, y);
                objects
                    .borrow()
                    .iter()
                    .find(|object| object.id == cells.object_id)
                    .and_then(|object| cell_handle_at(object, cells, page_index, local_x, local_y, zoom))
            });
            let cells_selected = viewport.selected_cells.is_some();
            drop(viewport);
            if let Some(hit) = handle_cursor {
                let names: &[&str] = match hit.kind {
                    CellHandleKind::Bottom | CellHandleKind::RowBottom => &["ns-resize", "row-resize", "n-resize"],
                    CellHandleKind::Right | CellHandleKind::Left => &["ew-resize", "col-resize", "e-resize"],
                };
                set_cursor_from_names(&widget, Some(names));
                return;
            }
            if cells_selected {
                // The widget's own corner handles are hidden, so the interior just moves the widget.
                let inside = selected_object_id.as_deref().is_some_and(|id| {
                    objects
                        .borrow()
                        .iter()
                        .find(|object| object.id == id)
                        .is_some_and(|object| {
                            rect_contains_point(&rect_to_points(&object.top_left_rect()), page_x, page_y)
                        })
                });
                set_cursor_from_names(
                    &widget,
                    inside.then(|| cursor_names_for_drag_mode(ObjectDragMode::Move)),
                );
                return;
            }
            // The end handles of a selected line.
            if let Some(id) = selected_object_id.as_deref()
                && let Some(handle) = line_handle_at(&objects.borrow(), id, page_x, page_y, zoom)
            {
                let names: &[&str] = if handle == LineEnd::Middle {
                    &["move", "all-scroll", "grab"]
                } else {
                    &["crosshair", "move"]
                };
                set_cursor_from_names(&widget, Some(names));
                return;
            }
            let cursor = selected_object_id
                .as_deref()
                .and_then(|id| {
                    selected_object_interaction(&objects.borrow(), id, page_x, page_y, zoom)
                })
                .map(cursor_names_for_drag_mode);
            set_cursor_from_names(&widget, cursor);
        }
    });
    motion.connect_leave(move |controller| {
        if let Some(widget) = controller.widget() {
            widget.set_cursor(None);
        }
    });
    area.add_controller(motion);
}

/// Installs scroll-wheel zooming on the editor canvas.
fn install_wheel_zoom(area: &gtk::DrawingArea, state: Rc<RefCell<EditorViewportState>>) {
    let scroll = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    let area_for_scroll = area.clone();
    scroll.connect_scroll(move |controller, _, delta_y| {
        if let Some(widget) = controller.widget() {
            let _ = widget.grab_focus();
        }
        let multiplier = if delta_y < 0.0 {
            ZOOM_STEP
        } else {
            1.0 / ZOOM_STEP
        };
        state.borrow_mut().zoom_by(
            multiplier,
            f64::from(area_for_scroll.width()),
            f64::from(area_for_scroll.height()),
        );
        area_for_scroll.queue_draw();
        gtk::glib::Propagation::Stop
    });
    area.add_controller(scroll);
}

/// Installs keyboard shortcuts for panning, zooming, and deleting selected objects.
fn install_keyboard_navigation(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<
        RefCell<crate::ui::workspace::page_layout::editor::selection::SelectionState>,
    >,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
) {
    // Ctrl+A is also caught at the window, because focus often sits in an inspector field after
    // a selection change. Text fields keep their own select-all.
    {
        let state = state.clone();
        let objects = objects.clone();
        let selection_state = selection_state.clone();
        let refresh_views = refresh_views.clone();
        let area_for_map = area.clone();
        let installed = Rc::new(Cell::new(false));
        area.connect_map(move |area| {
            if installed.replace(true) {
                return;
            }
            let Some(root) = area.root() else { return };
            let keys = gtk::EventControllerKey::new();
            keys.set_propagation_phase(gtk::PropagationPhase::Capture);
            let (state, objects, selection_state, refresh_views, area) = (
                state.clone(),
                objects.clone(),
                selection_state.clone(),
                refresh_views.clone(),
                area_for_map.clone(),
            );
            let root_for_focus = root.clone();
            keys.connect_key_pressed(move |_, key, _, modifiers| {
                let plain_ctrl = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK)
                    && !modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);
                if !plain_ctrl || !matches!(key, gtk::gdk::Key::a | gtk::gdk::Key::A) || !area.is_mapped() {
                    return gtk::glib::Propagation::Proceed;
                }
                let typing = root_for_focus
                    .focus()
                    .is_some_and(|focus| focus.is::<gtk::TextView>() || focus.is::<gtk::Text>() || focus.is::<gtk::Editable>());
                if typing {
                    return gtk::glib::Propagation::Proceed;
                }
                if select_all_table_cells(&state, &objects.borrow(), &selection_state) {
                    refresh_views();
                    area.queue_draw();
                    return gtk::glib::Propagation::Stop;
                }
                gtk::glib::Propagation::Proceed
            });
            if let Some(widget) = root.dynamic_cast_ref::<gtk::Widget>() {
                widget.add_controller(keys);
            }
        });
    }

    let key_controller = gtk::EventControllerKey::new();
    let area_for_key = area.clone();
    let report_file_path_for_key = report_file_path.clone();
    key_controller.connect_key_pressed(move |_, key, _, modifiers| {
        let control_pressed = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let shift_pressed = modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        if control_pressed && !shift_pressed && matches!(key, gtk::gdk::Key::a | gtk::gdk::Key::A) {
            if select_all_table_cells(&state, &objects.borrow(), &selection_state) {
                refresh_views();
                area_for_key.queue_draw();
                return gtk::glib::Propagation::Stop;
            }
        }
        if control_pressed && key == gtk::gdk::Key::z && !shift_pressed {
            let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            if super::undo_last_page_edit(
                &history,
                &objects,
                &state,
                &assets,
                &attachments,
                &assets_changed,
                &attachments_changed,
                &inspector_host,
                &area_for_key,
                &objects_changed,
                report_file_path_for_key.as_deref(),
                Some(&history_changed),
            ) {
                refresh_views();
                area_for_key.queue_draw();
            }
            return gtk::glib::Propagation::Stop;
        }
        if control_pressed
            && (key == gtk::gdk::Key::y || (key == gtk::gdk::Key::z && shift_pressed))
        {
            let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            if super::redo_last_page_edit(
                &history,
                &objects,
                &state,
                &assets,
                &attachments,
                &assets_changed,
                &attachments_changed,
                &inspector_host,
                &area_for_key,
                &objects_changed,
                report_file_path_for_key.as_deref(),
                Some(&history_changed),
            ) {
                refresh_views();
                area_for_key.queue_draw();
            }
            return gtk::glib::Propagation::Stop;
        }

        if key == gtk::gdk::Key::Delete {
            let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            if inspector::delete_selected_object(
                &state,
                &objects,
                &selection_state,
                &history,
                &history_changed,
                &objects_changed,
                &inspector_host,
            ) {
                refresh_views();
                area_for_key.queue_draw();
            }
            return gtk::glib::Propagation::Stop;
        }

        let mut state = state.borrow_mut();
        match key {
            gtk::gdk::Key::Left => state.pan_x += PAN_KEY_STEP_PX,
            gtk::gdk::Key::Right => state.pan_x -= PAN_KEY_STEP_PX,
            gtk::gdk::Key::Up => state.pan_y += PAN_KEY_STEP_PX,
            gtk::gdk::Key::Down => state.pan_y -= PAN_KEY_STEP_PX,
            gtk::gdk::Key::plus | gtk::gdk::Key::KP_Add | gtk::gdk::Key::equal => {
                state.zoom_by(
                    ZOOM_STEP,
                    f64::from(area_for_key.width()),
                    f64::from(area_for_key.height()),
                );
            }
            gtk::gdk::Key::minus | gtk::gdk::Key::KP_Subtract => {
                state.zoom_by(
                    1.0 / ZOOM_STEP,
                    f64::from(area_for_key.width()),
                    f64::from(area_for_key.height()),
                );
            }
            _ => return gtk::glib::Propagation::Proceed,
        }
        drop(state);
        area_for_key.queue_draw();
        gtk::glib::Propagation::Stop
    });
    area.add_controller(key_controller);
}

/// Installs right-button drag panning and the matching pan cursor.
fn install_right_button_pan(area: &gtk::DrawingArea, state: Rc<RefCell<EditorViewportState>>) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_SECONDARY);
    let drag_start_pan_x = Rc::new(Cell::new(0.0));
    let drag_start_pan_y = Rc::new(Cell::new(0.0));

    {
        let area_for_drag = area.clone();
        let state_for_drag = state.clone();
        let drag_start_pan_x = drag_start_pan_x.clone();
        let drag_start_pan_y = drag_start_pan_y.clone();
        drag.connect_drag_begin(move |gesture, _, _| {
            if let Some(widget) = gesture.widget() {
                let _ = widget.grab_focus();
            }
            let state = state_for_drag.borrow();
            drag_start_pan_x.set(state.pan_x);
            drag_start_pan_y.set(state.pan_y);
            drop(state);
            set_pan_cursor(&area_for_drag, true);
        });
    }

    {
        let area_for_drag = area.clone();
        let state_for_drag = state.clone();
        let drag_start_pan_x = drag_start_pan_x.clone();
        let drag_start_pan_y = drag_start_pan_y.clone();
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            let mut state = state_for_drag.borrow_mut();
            state.pan_x = drag_start_pan_x.get() + offset_x;
            state.pan_y = drag_start_pan_y.get() + offset_y;
            drop(state);
            area_for_drag.queue_draw();
        });
    }

    {
        let area_for_drag = area.clone();
        drag.connect_drag_end(move |_, _, _| {
            set_pan_cursor(&area_for_drag, false);
        });
    }
    area.add_controller(drag);
}

/// Internal state for dragging a table header cell to a new column position.
struct ColumnDragState {
    /// The table object being edited.
    object_id: String,
    /// Index of the dragged column in the table's full column list.
    source_index: usize,
    /// Screen position where the drag began.
    start: (f64, f64),
    /// Column index to drop next to, and whether the drop is after it.
    target: Option<(usize, bool)>,
    /// Set when the press was on a resize handle.
    resize: Option<ResizeState>,
    /// Where the column was picked up: its editor page, its edges there, and how far from its
    /// left edge the pointer was. Set for a move.
    grab: Option<(usize, f64, f64, f64)>,
}

/// A line end being dragged.
#[derive(Clone)]
struct LineDragState {
    object_id: String,
    end: LineEnd,
    /// The line as it was when the drag began.
    original: crate::state::LineObjectV1,
}

/// Internal drag state for the active object interaction.
#[derive(Clone)]
struct ObjectDragState {
    /// The affected object ID.
    object_id: String,
    /// Current drag mode.
    mode: ObjectDragMode,
    /// Original object origin.
    origin: FrameOriginV1,
    /// Original rectangle before drag began.
    original_rect: PointRect,
}
