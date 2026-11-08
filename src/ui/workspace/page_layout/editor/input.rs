use std::cell::{Cell, RefCell};
use std::path::PathBuf;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::column_drag::{
    ColumnDropIndicator, column_at, in_header_band, move_column_to, table_geometry,
};
use super::{PAN_KEY_STEP_PX, ZOOM_STEP, object_frame, object_page_id};
use crate::state::{
    EditHistory, FrameOriginV1, PageFrameV1, PageObjectV1, ReportAssetsV1, ReportAttachmentsV1,
};
use crate::ui::workspace::page_layout::editor::inspector;
use crate::ui::workspace::page_layout::editor::interaction::{
    PointRect, cursor_names_for_drag_mode, drag_snap_point_for_rect, rect_from_points,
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
    click.connect_released(move |gesture, _, x, y| {
        if suppressed_by_drag.replace(false) {
            return;
        }
        if let Some(widget) = gesture.widget() {
            let _ = widget.grab_focus();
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
    // Set while a table header cell is being dragged to a new column position.
    let column_drag: Rc<RefCell<Option<ColumnDragState>>> = Rc::new(RefCell::new(None));

    {
        let state = state.clone();
        let objects = objects.clone();
        let drag_state = drag_state.clone();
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
                                // Put back the width the live resize changed.
                                let index = active.source_index;
                                crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame_without_recording(
                                    &objects_for_escape,
                                    &active.object_id,
                                    |table| {
                                        if let Some(column) = table.table.columns.get_mut(index) {
                                            column.width = resize.original_width;
                                        }
                                    },
                                );
                            }
                            state.borrow_mut().column_drop = None;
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
            let rect = rect_to_points(&object.top_left_rect());
            let mode = selected_object_drag_mode(&rect, page_x, page_y, zoom);
            // A press on a table header cell (not a resize handle) starts a column drag.
            if !matches!(mode, Some(ObjectDragMode::Resize(_)))
                && let Some((table_x, table_y, table_width, table)) = table_geometry(object)
            {
                let (page_index, local_x, local_y) = state.borrow().screen_to_page_index(x, y);
                if in_header_band(table_y, local_y)
                    && let Some(hit) = column_at(table_x, table_width, table, page_index, local_x)
                {
                    column_drag.replace(Some(ColumnDragState {
                        object_id: object.id.clone(),
                        source_index: hit.column_index,
                        start: (x, y),
                        target: None,
                        resize: ((hit.right - local_x).abs() * zoom <= 8.0).then(|| ColumnResize {
                            original_width: table.table.columns[hit.column_index].width,
                            latest_width: table.table.columns[hit.column_index].width,
                            zoom,
                            max_width: table_width,
                        }),
                    }));
                    drag_state.replace(None);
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
        drag.connect_drag_update(move |_, offset_x, offset_y| {
            if let Some(active) = column_drag.borrow_mut().as_mut() {
                if offset_x.hypot(offset_y) > 2.0 {
                    suppressed_click.set(true);
                }
                if let Some(resize) = active.resize.as_mut() {
                    // Dragging a column's right edge changes its width live; the edit is recorded on release.
                    let width = (resize.original_width + offset_x / resize.zoom).clamp(20.0, resize.max_width.max(20.0));
                    resize.latest_width = width;
                    let index = active.source_index;
                    crate::ui::workspace::page_layout::editor::widgets::query_table::child::update_query_table_frame_without_recording(
                        &objects,
                        &active.object_id,
                        |table| {
                            if let Some(column) = table.table.columns.get_mut(index) {
                                column.width = width;
                            }
                        },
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
                            height: crate::ui::workspace::page_layout::common::query_table::QUERY_TABLE_HEADER_HEIGHT_POINTS,
                        };
                        Some((hit.column_index, after, indicator))
                    });
                active.target = target.map(|(index, after, _)| (index, after));
                state.borrow_mut().column_drop = target.map(|(_, _, indicator)| indicator);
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
        drag.connect_drag_end(move |_, _, _| {
            if let Some(active) = column_drag.replace(None) {
                state.borrow_mut().column_drop = None;
                if let Some(resize) = active.resize {
                    use crate::ui::workspace::page_layout::editor::widgets::query_table::child::{
                        update_query_table_frame, update_query_table_frame_without_recording,
                    };
                    let index = active.source_index;
                    // Put the original width back silently, then apply the final one as one recorded edit.
                    update_query_table_frame_without_recording(&objects, &active.object_id, |table| {
                        if let Some(column) = table.table.columns.get_mut(index) {
                            column.width = resize.original_width;
                        }
                    });
                    update_query_table_frame(
                        &objects,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &active.object_id,
                        |table| {
                            if let Some(column) = table.table.columns.get_mut(index) {
                                column.width = resize.latest_width;
                            }
                        },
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
            drop(viewport);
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
    let key_controller = gtk::EventControllerKey::new();
    let area_for_key = area.clone();
    let report_file_path_for_key = report_file_path.clone();
    key_controller.connect_key_pressed(move |_, key, _, modifiers| {
        let control_pressed = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let shift_pressed = modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);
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
    /// Set when the press was on a column's right edge: the width at the start and the latest width.
    resize: Option<ColumnResize>,
}

/// Width bookkeeping for dragging a column edge.
#[derive(Clone, Copy)]
struct ColumnResize {
    original_width: f64,
    latest_width: f64,
    zoom: f64,
    max_width: f64,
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
