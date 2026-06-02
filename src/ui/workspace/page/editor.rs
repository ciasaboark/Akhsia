use std::cell::{Cell, RefCell};
use std::collections::BTreeSet;
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

use super::WorkspaceInput;
use super::geometry_controls;
use super::layout_adapter::{PageSetSummary, length_to_points, page_size_points};
use super::render_plan::{paginate_query_table_columns, query_table_page_count};
use super::selection::{SelectionPropertyStateV1, SelectionStateV1, SelectionTargetV1};
use super::widget_tree;
use crate::state::{
    DEFAULT_EDIT_HISTORY_LIMIT, EditHistory, LengthV1, PageFrameV1, PageLayoutEdit,
    PageObjectKindV1, PageObjectV1, RectV1, StrokeV1, TextAlignmentV1, TextFrameObjectV1,
    TextOverflowModeV1, TextRenderContextV1, TextRunV1, TextStyleV1,
};

const FIT_MARGIN_PX: f64 = 32.0;
const HANDLE_SIZE_PX: f64 = 8.0;
const INSPECTOR_WIDTH_PX: i32 = 280;
const MAX_ZOOM: f64 = 5.0;
const MIN_OBJECT_SIZE_PT: f64 = 4.0;
const MIN_ZOOM: f64 = 0.10;
const PAN_KEY_STEP_PX: f64 = 32.0;
const PAGE_SHADOW_OFFSET_PX: f64 = 8.0;
const CONTINUATION_PAGE_GAP_PX: f64 = 28.0;
const ZOOM_STEP: f64 = 1.12;

thread_local! {
    /// Stores callbacks for the currently rendered page editor.
    static ACTIVE_PAGE_EDITOR: RefCell<Option<ActivePageEditor>> = const { RefCell::new(None) };
}

/// Builds the basic page-set editor view for one logical page set.
pub(super) fn build(
    page_set: PageSetSummary,
    report_id: u64,
    report_title: &str,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let widget_tree_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    widget_tree_host.set_width_request(260);
    widget_tree_host.set_size_request(260, -1);
    widget_tree_host.set_hexpand(false);
    widget_tree_host.set_vexpand(true);
    widget_tree_host.set_halign(gtk::Align::Start);
    widget_tree_host.add_css_class("page-layout-sidebar");

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
    let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    inspector_host.set_width_request(INSPECTOR_WIDTH_PX);
    inspector_host.set_size_request(INSPECTOR_WIDTH_PX, -1);
    inspector_host.set_hexpand(false);
    inspector_host.set_halign(gtk::Align::End);
    inspector_host.add_css_class("page-layout-editor-sidebar");
    inspector_host.set_vexpand(true);
    show_empty_inspector(&inspector_host);

    let page = build_editor_page(
        page_set,
        report_id,
        report_title.to_string(),
        &widget_tree_host,
        &inspector_host,
        input_sender,
        on_objects_changed,
    );
    scroller.set_child(Some(&page));
    root.append(&widget_tree_host);
    root.append(&scroller);
    root.append(&inspector_host);

    root.upcast()
}

/// Clears the active page editor command target when the editor view is not rendered.
pub(super) fn clear_active_page_editor() {
    ACTIVE_PAGE_EDITOR.with(|active_editor| active_editor.replace(None));
}

/// Requests undo from the currently rendered page editor.
pub(super) fn undo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .and_then(|editor| editor.undo())
    })
}

/// Requests redo from the currently rendered page editor.
pub(super) fn redo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .and_then(|editor| editor.redo())
    })
}

/// Marks the active page editor history as saved when it belongs to the report.
pub(super) fn mark_active_page_editor_saved(report_id: u64) -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .filter(|editor| editor.report_id == report_id)
            .map(|editor| editor.mark_saved())
    })
}

/// Builds a drawing area that renders one editable logical page template.
fn build_editor_page(
    page_set: PageSetSummary,
    report_id: u64,
    report_title: String,
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
) -> gtk::DrawingArea {
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let state = Rc::new(RefCell::new(EditorViewportState::new(
        page_width,
        page_height,
    )));
    let objects = Rc::new(RefCell::new(page_set.objects));
    let selection_state = Rc::new(RefCell::new(SelectionStateV1::new()));
    let expanded_widget_ids = Rc::new(RefCell::new(
        objects
            .borrow()
            .iter()
            .filter(|object| matches!(object.kind, PageObjectKindV1::QueryTable(_)))
            .map(|object| object.id.clone())
            .collect::<BTreeSet<_>>(),
    ));
    let page_id = page_set.page_id.clone();
    let objects_changed: Rc<dyn Fn()> = Rc::new({
        let objects = objects.clone();
        move || on_objects_changed(page_id.clone(), objects.borrow().clone())
    });
    let history = Rc::new(RefCell::new(EditHistory::new(DEFAULT_EDIT_HISTORY_LIMIT)));
    let history_changed: Rc<dyn Fn(bool, bool, bool)> =
        Rc::new(move |can_undo: bool, can_redo: bool, is_dirty: bool| {
        input_sender.emit(WorkspaceInput::PageEditHistoryChanged {
            report_id,
            can_undo,
            can_redo,
            is_dirty: Some(is_dirty),
        });
    });

    let area = gtk::DrawingArea::new();
    update_editor_canvas_extent(&area, &state, &objects.borrow());
    area.set_focusable(true);
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.add_css_class("page-layout-editor-page");
    {
        let state = state.clone();
        let objects = objects.clone();
        let report_title = report_title.clone();
        area.set_draw_func(move |_, context, width, height| {
            draw_editor_view(context, width, height, &state, &objects.borrow(), &report_title);
        });
    }

    let refresh_sidebars = {
        let widget_tree_host = widget_tree_host.clone();
        let inspector_host = inspector_host.clone();
        let objects = objects.clone();
        let selection_state = selection_state.clone();
        let expanded_widget_ids = expanded_widget_ids.clone();
        let state = state.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let area = area.clone();
        let report_title = report_title.clone();
        Rc::new(move || {
            refresh_editor_sidebars(
                &widget_tree_host,
                &inspector_host,
                &objects,
                &selection_state,
                &expanded_widget_ids,
                &state,
                &history,
                &history_changed,
                &objects_changed,
                &area,
                &report_title,
            );
        })
    };

    let primary_drag_suppressed_click = Rc::new(Cell::new(false));
    install_primary_selection(
        &area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_sidebars.clone(),
        primary_drag_suppressed_click.clone(),
    );
    install_primary_object_drag(
        &area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_sidebars.clone(),
        primary_drag_suppressed_click,
    );
    install_hover_cursor(&area, state.clone(), objects.clone());
    install_wheel_zoom(&area, state.clone());
    install_keyboard_navigation(
        &area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_sidebars.clone(),
    );
    install_right_button_pan(&area, state.clone());
    refresh_sidebars();
    register_active_page_editor(
        report_id,
        &area,
        state,
        objects,
        history,
        history_changed,
        objects_changed,
        inspector_host.clone(),
    );

    area
}

/// Stores the current editor viewport transform and selected object.
struct EditorViewportState {
    page_width: f64,
    page_height: f64,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    fit_initialized: bool,
    selected_object_id: Option<String>,
}

/// Identifies one resize handle around a selected page object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ResizeHandle {
    NorthWest,
    North,
    NorthEast,
    East,
    SouthEast,
    South,
    SouthWest,
    West,
}

/// Describes what a primary-button drag should do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ObjectDragMode {
    Move,
    Resize(ResizeHandle),
}

/// Stores the object geometry captured when an object drag begins.
#[derive(Clone, Debug)]
struct ObjectDragState {
    object_id: String,
    mode: ObjectDragMode,
    original_rect: PointRect,
}

/// Page-layout edit command type used by this local editor instance.
type PageEditorEdit = PageLayoutEdit;

/// Stores command callbacks for the currently rendered page editor.
#[derive(Clone)]
struct ActivePageEditor {
    report_id: u64,
    undo: Rc<dyn Fn() -> Option<(bool, bool, bool)>>,
    redo: Rc<dyn Fn() -> Option<(bool, bool, bool)>>,
    mark_saved: Rc<dyn Fn() -> (bool, bool, bool)>,
}

impl ActivePageEditor {
    /// Requests an undo and returns the updated history state.
    fn undo(&self) -> Option<(u64, bool, bool, bool)> {
        let (can_undo, can_redo, is_dirty) = (self.undo)()?;
        Some((self.report_id, can_undo, can_redo, is_dirty))
    }

    /// Requests a redo and returns the updated history state.
    fn redo(&self) -> Option<(u64, bool, bool, bool)> {
        let (can_undo, can_redo, is_dirty) = (self.redo)()?;
        Some((self.report_id, can_undo, can_redo, is_dirty))
    }

    /// Marks the current editor revision as saved and returns the updated state.
    fn mark_saved(&self) -> (u64, bool, bool, bool) {
        let (can_undo, can_redo, is_dirty) = (self.mark_saved)();
        (self.report_id, can_undo, can_redo, is_dirty)
    }
}

/// Registers the editor instance that shell-level undo/redo commands should target.
fn register_active_page_editor(
    report_id: u64,
    canvas: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    inspector_host: gtk::Box,
) {
    let canvas_for_undo = canvas.clone();
    let state_for_undo = state.clone();
    let objects_for_undo = objects.clone();
    let history_for_undo = history.clone();
    let history_changed_for_undo = history_changed.clone();
    let objects_changed_for_undo = objects_changed.clone();
    let inspector_for_undo = inspector_host.clone();
    let undo = Rc::new(move || {
        if undo_last_page_edit(
            &history_for_undo,
            &objects_for_undo,
            &state_for_undo,
            &inspector_for_undo,
            &canvas_for_undo,
            &objects_changed_for_undo,
            Some(&history_changed_for_undo),
        ) {
            canvas_for_undo.queue_draw();
            let history = history_for_undo.borrow();
            return Some((history.can_undo(), history.can_redo(), history.is_dirty()));
        }
        None
    });

    let canvas_for_redo = canvas.clone();
    let history_for_mark_saved = history.clone();
    let objects_changed_for_redo = objects_changed.clone();
    let redo = Rc::new(move || {
        if redo_last_page_edit(
            &history,
            &objects,
            &state,
            &inspector_host,
            &canvas_for_redo,
            &objects_changed_for_redo,
            Some(&history_changed),
        ) {
            canvas_for_redo.queue_draw();
            let history = history.borrow();
            return Some((history.can_undo(), history.can_redo(), history.is_dirty()));
        }
        None
    });
    let mark_saved = Rc::new(move || {
        let mut history = history_for_mark_saved.borrow_mut();
        history.mark_saved();
        (history.can_undo(), history.can_redo(), history.is_dirty())
    });

    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor.replace(Some(ActivePageEditor {
            report_id,
            undo,
            redo,
            mark_saved,
        }));
    });
}

impl EditorViewportState {
    /// Creates viewport state for one page-sized editor surface.
    fn new(page_width: f64, page_height: f64) -> Self {
        Self {
            page_width,
            page_height,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            fit_initialized: false,
            selected_object_id: None,
        }
    }

    /// Initializes the viewport so the whole page is visible and centered.
    fn fit_page_if_needed(&mut self, viewport_width: f64, viewport_height: f64) {
        if self.fit_initialized || viewport_width <= 0.0 || viewport_height <= 0.0 {
            return;
        }

        let available_width = (viewport_width - FIT_MARGIN_PX).max(1.0);
        let available_height = (viewport_height - FIT_MARGIN_PX).max(1.0);
        let page_width = self.page_width + PAGE_SHADOW_OFFSET_PX;
        let page_height = self.page_height + PAGE_SHADOW_OFFSET_PX;
        self.zoom = (available_width / page_width)
            .min(available_height / page_height)
            .clamp(MIN_ZOOM, MAX_ZOOM);
        self.center_page(viewport_width, viewport_height);
        self.fit_initialized = true;
    }

    /// Centers the page in the current editor viewport.
    fn center_page(&mut self, viewport_width: f64, viewport_height: f64) {
        let rendered_width = (self.page_width + PAGE_SHADOW_OFFSET_PX) * self.zoom;
        let rendered_height = (self.page_height + PAGE_SHADOW_OFFSET_PX) * self.zoom;
        self.pan_x = ((viewport_width - rendered_width) / 2.0).max(FIT_MARGIN_PX / 2.0);
        self.pan_y = ((viewport_height - rendered_height) / 2.0).max(FIT_MARGIN_PX / 2.0);
    }

    /// Applies a zoom multiplier around the center of the visible viewport.
    fn zoom_by(&mut self, multiplier: f64, viewport_width: f64, viewport_height: f64) {
        if multiplier <= 0.0 || viewport_width <= 0.0 || viewport_height <= 0.0 {
            return;
        }

        let old_zoom = self.zoom;
        let new_zoom = (self.zoom * multiplier).clamp(MIN_ZOOM, MAX_ZOOM);
        if (new_zoom - old_zoom).abs() < f64::EPSILON {
            return;
        }

        /*
         * Keep the page point under the viewport center fixed while changing
         * scale. This makes keyboard and wheel zoom feel stable even before a
         * future cursor-anchored zoom is added.
         */
        let center_x = viewport_width / 2.0;
        let center_y = viewport_height / 2.0;
        let anchor_page_x = (center_x - self.pan_x) / old_zoom;
        let anchor_page_y = (center_y - self.pan_y) / old_zoom;
        self.zoom = new_zoom;
        self.pan_x = center_x - anchor_page_x * new_zoom;
        self.pan_y = center_y - anchor_page_y * new_zoom;
    }

    /// Converts a screen coordinate in the editor viewport into page points.
    fn screen_to_page(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.pan_x) / self.zoom, (y - self.pan_y) / self.zoom)
    }
}

/// Draws the editor page, object frames, and current selection using viewport state.
fn draw_editor_view(
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
    report_title: &str,
) {
    let mut state = state.borrow_mut();
    state.fit_page_if_needed(f64::from(width), f64::from(height));
    let zoom = state.zoom;
    let pan_x = state.pan_x;
    let pan_y = state.pan_y;
    let page_width = state.page_width;
    let page_height = state.page_height;
    let selected_object_id = state.selected_object_id.clone();
    drop(state);

    let continuation_pages = page_continuation_count(objects, page_width);
    let page_stride = page_width + CONTINUATION_PAGE_GAP_PX;
    for page_index in 0..continuation_pages {
        let _ = context.save();
        context.translate(pan_x + page_stride * page_index as f64, pan_y);
        context.scale(zoom, zoom);
        draw_page_shell(context, page_width, page_height);
        draw_page_objects(
            context,
            objects,
            selected_object_id.as_deref(),
            report_title,
            zoom,
            page_index,
            continuation_pages,
        );
        if page_index > 0 {
            context.set_source_rgba(1.0, 1.0, 1.0, 0.26);
            context.rectangle(0.0, 0.0, page_width, page_height);
            let _ = context.fill();
        }
        let _ = context.restore();
    }
}

/// Installs primary-click object selection on the editor canvas.
fn install_primary_selection(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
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
            selection_state.borrow_mut().replace(SelectionTargetV1::Widget {
                widget_id: selected_object_id.clone(),
            });
            state.borrow_mut().selected_object_id = Some(selected_object_id);
        } else {
            selection_state.borrow_mut().clear();
        }
        let _ = (&history, &history_changed, &objects_changed, &area_for_click);
        refresh_views();
        area_for_click.queue_draw();
    });
    area.add_controller(click);
}

/// Installs primary-button dragging for moving or resizing the selected object.
fn install_primary_object_drag(
    area: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
    suppressed_click: Rc<Cell<bool>>,
) {
    let drag = gtk::GestureDrag::new();
    drag.set_button(gtk::gdk::BUTTON_PRIMARY);
    let drag_state: Rc<RefCell<Option<ObjectDragState>>> = Rc::new(RefCell::new(None));

    {
        let state = state.clone();
        let objects = objects.clone();
        let drag_state = drag_state.clone();
        drag.connect_drag_begin(move |gesture, x, y| {
            if let Some(widget) = gesture.widget() {
                let _ = widget.grab_focus();
            }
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
            drag_state.replace(mode.map(|mode| ObjectDragState {
                object_id: object.id.clone(),
                mode,
                original_rect: rect,
            }));
        });
    }

    {
        let state = state.clone();
        let objects = objects.clone();
        let drag_state = drag_state.clone();
        let area_for_drag = area.clone();
        let suppressed_click = suppressed_click.clone();
        drag.connect_drag_update(move |_, offset_x, offset_y| {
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
            let zoom = state.borrow().zoom;
            let dx = offset_x / zoom;
            let dy = offset_y / zoom;
            let next_rect = transformed_drag_rect(drag.mode, &drag.original_rect, dx, dy);
            update_object_frame_from_drag(&objects, &selected_object_id, &next_rect);
            area_for_drag.queue_draw();
        });
    }

    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let area_for_drag_end = area.clone();
        let drag_state = drag_state.clone();
        drag.connect_drag_end(move |_, _, _| {
            let Some(drag) = drag_state.replace(None) else {
                return;
            };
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
                let _ = (&selection_state, &state, &objects, &history, &area_for_drag_end);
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
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    refresh_views: Rc<dyn Fn()>,
) {
    let key_controller = gtk::EventControllerKey::new();
    let area_for_key = area.clone();
    key_controller.connect_key_pressed(move |_, key, _, modifiers| {
        let control_pressed = modifiers.contains(gtk::gdk::ModifierType::CONTROL_MASK);
        let shift_pressed = modifiers.contains(gtk::gdk::ModifierType::SHIFT_MASK);
        if control_pressed && key == gtk::gdk::Key::z && !shift_pressed {
            let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            if undo_last_page_edit(
                &history,
                &objects,
                &state,
                &inspector_host,
                &area_for_key,
                &objects_changed,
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
            if redo_last_page_edit(
                &history,
                &objects,
                &state,
                &inspector_host,
                &area_for_key,
                &objects_changed,
                Some(&history_changed),
            ) {
                refresh_views();
                area_for_key.queue_draw();
            }
            return gtk::glib::Propagation::Stop;
        }

        if key == gtk::gdk::Key::Delete {
            let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
            if delete_selected_object(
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

/// Draws the editable page paper and its shadow.
fn draw_page_shell(context: &gtk::cairo::Context, page_width: f64, page_height: f64) {
    context.set_source_rgba(0.0, 0.0, 0.0, 0.18);
    context.rectangle(
        PAGE_SHADOW_OFFSET_PX,
        PAGE_SHADOW_OFFSET_PX,
        page_width,
        page_height,
    );
    let _ = context.fill();

    context.set_source_rgb(1.0, 1.0, 1.0);
    context.rectangle(0.0, 0.0, page_width, page_height);
    let _ = context.fill_preserve();
    context.set_source_rgb(0.70, 0.70, 0.70);
    context.set_line_width(1.0);
    let _ = context.stroke();
}

/// Draws visible page objects and their editor bounding boxes.
fn draw_page_objects(
    context: &gtk::cairo::Context,
    objects: &[PageObjectV1],
    selected_object_id: Option<&str>,
    report_title: &str,
    zoom: f64,
    page_index: usize,
    page_count: usize,
) {
    for object in objects.iter().filter(|object| object.visible) {
        if page_index > 0 && !matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
            continue;
        }
        let rect = rect_to_points(&object.top_left_rect());
        if let PageObjectKindV1::TextFrame(text_frame) = &object.kind {
            draw_text_frame(context, &rect, text_frame, report_title);
        }

        let selected = selected_object_id == Some(object.id.as_str());
        if selected {
            context.set_source_rgba(0.20, 0.72, 1.0, 0.22);
        } else {
            context.set_source_rgba(0.55, 0.55, 0.55, 0.16);
        }
        context.rectangle(rect.x, rect.y, rect.width, rect.height);
        let _ = context.fill_preserve();
        if selected {
            context.set_source_rgb(0.10, 0.65, 1.0);
            context.set_line_width(2.2);
        } else {
            context.set_source_rgb(0.45, 0.45, 0.45);
            context.set_line_width(1.5);
        }
        let _ = context.stroke();
        if selected {
            draw_resize_handles(context, &rect, zoom);
        }
        if let PageObjectKindV1::QueryTable(query_table) = &object.kind {
            draw_query_table_widget(
                context,
                object,
                query_table,
                page_index,
                page_count,
            );
        }
    }
}

/// Draws a page query table and the visible column slice for one continuation page.
fn draw_query_table_widget(
    context: &gtk::cairo::Context,
    object: &PageObjectV1,
    query_table: &crate::state::QueryTableFrameObjectV1,
    page_index: usize,
    _page_count: usize,
) {
    let rect = rect_to_points(&object.top_left_rect());
    let slices = paginate_query_table_columns(&query_table.table.columns, rect.width);
    let Some(columns) = slices.get(page_index) else {
        return;
    };

    let header_height = 18.0;
    let x = rect.x;
    let mut cursor_x = x;
    context.save().ok();
    if page_index > 0 {
        context.set_source_rgba(0.2, 0.34, 0.48, 0.16);
    } else {
        context.set_source_rgba(0.2, 0.34, 0.48, 0.12);
    }
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.fill_preserve();
    context.set_source_rgb(0.2, 0.34, 0.48);
    context.set_line_width(1.0);
    let _ = context.stroke();

    for column in columns {
        let width = column.width.max(1.0);
        context.set_source_rgba(0.94, 0.96, 0.99, if page_index > 0 { 0.84 } else { 1.0 });
        context.rectangle(cursor_x, rect.y, width, header_height);
        let _ = context.fill_preserve();
        context.set_source_rgb(0.2, 0.34, 0.48);
        let _ = context.stroke();
        context.move_to(cursor_x + 3.0, rect.y + 12.0);
        let _ = context.show_text(&column.label);
        cursor_x += width;
    }

    context.move_to(rect.x + 4.0, rect.y + rect.height - 4.0);
    let _ = context.show_text(&format!(
        "{} page {} / {}",
        query_table.query_name,
        page_index + 1,
        query_table_page_count(&query_table.table.columns, rect.width)
    ));
    let _ = context.restore();
}

/// Draws square resize handles around the selected object.
fn draw_resize_handles(context: &gtk::cairo::Context, rect: &PointRect, zoom: f64) {
    let handle_size = handle_size_points(zoom);
    for (_, x, y) in resize_handle_centers(rect) {
        context.set_source_rgb(1.0, 1.0, 1.0);
        context.rectangle(
            x - handle_size / 2.0,
            y - handle_size / 2.0,
            handle_size,
            handle_size,
        );
        let _ = context.fill_preserve();
        context.set_source_rgb(0.10, 0.65, 1.0);
        context.set_line_width(1.0 / zoom.max(MIN_ZOOM));
        let _ = context.stroke();
    }
}

/// Draws a text frame using its saved font, color, and alignment settings.
fn draw_text_frame(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    text_frame: &TextFrameObjectV1,
    report_title: &str,
) {
    draw_text_frame_background(context, rect, text_frame);
    let text = text_frame.render_plain_text(&TextRenderContextV1 {
        report_title: report_title.to_string(),
        generated_date: current_generated_date_text(),
        page_number: 1,
    });
    if text.is_empty() {
        return;
    }

    let _ = context.save();
    if matches!(text_frame.overflow, TextOverflowModeV1::Clip) {
        context.rectangle(rect.x, rect.y, rect.width, rect.height);
        context.clip();
    }

    apply_text_style(context, &text_frame.style, 1.0);
    let extents = context.text_extents(&text).ok();
    let text_width = extents
        .as_ref()
        .map(|extents| extents.width())
        .unwrap_or(0.0);
    let text_height = extents
        .as_ref()
        .map(|extents| extents.height())
        .unwrap_or(length_to_points(text_frame.style.font_size));
    let x = aligned_text_x(rect, text_width, text_frame.style.alignment);
    let y = rect.y + ((rect.height - text_height) / 2.0).max(0.0) + text_height;
    context.move_to(x, y);
    let _ = context.show_text(&text);
    if text_frame.style.underline {
        context.set_line_width((length_to_points(text_frame.style.font_size) / 14.0).max(0.75));
        context.move_to(x, y + 2.0);
        context.line_to(x + text_width, y + 2.0);
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_text_frame_border(context, rect, text_frame);
}

/// Returns the number of horizontal continuation pages required by the current objects.
fn page_continuation_count(objects: &[PageObjectV1], _page_width: f64) -> usize {
    let continuation_pages = objects
        .iter()
        .filter_map(|object| match &object.kind {
            PageObjectKindV1::QueryTable(query_table) => Some(query_table_page_count(
                &query_table.table.columns,
                length_to_points(object.top_left_rect().width),
            )),
            _ => None,
        })
        .max()
        .unwrap_or(1);
    continuation_pages.max(1)
}

/// Updates the drawing area size so continuation pages remain reachable by scrolling.
fn update_editor_canvas_extent(
    area: &gtk::DrawingArea,
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &[PageObjectV1],
) {
    let state = state.borrow();
    let continuation_pages = page_continuation_count(objects, state.page_width);
    let content_width = (state.page_width + CONTINUATION_PAGE_GAP_PX) * continuation_pages as f64;
    let content_height = state.page_height + PAGE_SHADOW_OFFSET_PX;
    area.set_content_width(content_width.ceil() as i32);
    area.set_content_height(content_height.ceil() as i32);
}

/// Draws the optional background fill for a text frame.
fn draw_text_frame_background(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    text_frame: &TextFrameObjectV1,
) {
    let Some(color) = text_frame.background_color.as_deref() else {
        return;
    };
    let Some((red, green, blue, alpha)) = parse_hex_color(color) else {
        return;
    };
    let _ = context.save();
    context.set_source_rgba(red, green, blue, alpha);
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.fill();
    let _ = context.restore();
}

/// Draws the optional text frame border.
fn draw_text_frame_border(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    text_frame: &TextFrameObjectV1,
) {
    let Some(border) = text_frame.border.as_ref() else {
        return;
    };
    let (red, green, blue, _) = parse_hex_color(&border.color).unwrap_or((0.0, 0.0, 0.0, 1.0));
    let _ = context.save();
    context.set_source_rgba(red, green, blue, f64::from(border.alpha) / 255.0);
    context.set_line_width(length_to_points(border.width).max(0.5));
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.stroke();
    let _ = context.restore();
}

/// Applies text style values to a Cairo context before drawing text.
fn apply_text_style(context: &gtk::cairo::Context, style: &TextStyleV1, scale: f64) {
    let slant = if style.italic {
        gtk::cairo::FontSlant::Italic
    } else {
        gtk::cairo::FontSlant::Normal
    };
    let weight = if style.bold {
        gtk::cairo::FontWeight::Bold
    } else {
        gtk::cairo::FontWeight::Normal
    };
    context.select_font_face(&style.font_family, slant, weight);
    context.set_font_size((length_to_points(style.font_size) * scale).max(1.0));
    let (red, green, blue, alpha) =
        parse_hex_color(&style.color).unwrap_or((0.12, 0.13, 0.14, 1.0));
    context.set_source_rgba(red, green, blue, alpha);
}

/// Returns the baseline x position for one aligned line of text.
fn aligned_text_x(rect: &PointRect, text_width: f64, alignment: TextAlignmentV1) -> f64 {
    match alignment {
        TextAlignmentV1::Left => rect.x + 2.0,
        TextAlignmentV1::Center => rect.x + ((rect.width - text_width) / 2.0).max(0.0),
        TextAlignmentV1::Right => rect.x + (rect.width - text_width - 2.0).max(0.0),
    }
}

/// Parses a six-digit hex color into normalized Cairo channel values.
fn parse_hex_color(value: &str) -> Option<(f64, f64, f64, f64)> {
    let hex = value.strip_prefix('#')?;
    if hex.len() != 6 {
        return None;
    }
    let red = u8::from_str_radix(&hex[0..2], 16).ok()?;
    let green = u8::from_str_radix(&hex[2..4], 16).ok()?;
    let blue = u8::from_str_radix(&hex[4..6], 16).ok()?;
    Some((
        f64::from(red) / 255.0,
        f64::from(green) / 255.0,
        f64::from(blue) / 255.0,
        1.0,
    ))
}

/// Parses a CSS hex color into a GDK color for color swatch buttons.
fn rgba_from_hex(value: &str) -> gtk::gdk::RGBA {
    gtk::gdk::RGBA::parse(value).unwrap_or_else(|_| gtk::gdk::RGBA::new(0.0, 0.0, 0.0, 1.0))
}

/// Converts one GDK color into the six-digit hex format stored in page layout objects.
fn hex_from_rgba(value: &gtk::gdk::RGBA) -> String {
    format!(
        "#{:02x}{:02x}{:02x}",
        (value.red().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.green().clamp(0.0, 1.0) * 255.0).round() as u8,
        (value.blue().clamp(0.0, 1.0) * 255.0).round() as u8
    )
}

/// Returns the current generated date text used by preview-only page rendering.
fn current_generated_date_text() -> String {
    gtk::glib::DateTime::now_local()
        .and_then(|date_time| date_time.format("%Y-%m-%d %H:%M"))
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Rebuilds the widget tree and inspector for the current editor selection.
fn refresh_editor_sidebars(
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    expanded_widget_ids: &Rc<RefCell<BTreeSet<String>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    canvas: &gtk::DrawingArea,
    report_title: &str,
) {
    update_editor_canvas_extent(canvas, state, &objects.borrow());
    state.borrow_mut().selected_object_id = selection_state
        .borrow()
        .primary_widget_id()
        .map(ToString::to_string);

    let refresh_again = {
        let widget_tree_host = widget_tree_host.clone();
        let inspector_host = inspector_host.clone();
        let objects = objects.clone();
        let selection_state = selection_state.clone();
        let expanded_widget_ids = expanded_widget_ids.clone();
        let state = state.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let canvas = canvas.clone();
        let report_title = report_title.to_string();
        Rc::new(move || {
            refresh_editor_sidebars(
                &widget_tree_host,
                &inspector_host,
                &objects,
                &selection_state,
                &expanded_widget_ids,
                &state,
                &history,
                &history_changed,
                &objects_changed,
                &canvas,
                &report_title,
            );
        })
    };

    {
        let objects_snapshot = objects.borrow();
        widget_tree::show_widget_tree_sidebar(
            widget_tree_host,
            report_title,
            &objects_snapshot,
            selection_state.clone(),
            expanded_widget_ids.clone(),
            {
                let refresh_again = refresh_again.clone();
                move |_| {
                    refresh_again();
                }
            },
            {
                let refresh_again = refresh_again.clone();
                move || {
                    refresh_again();
                }
            },
        );
    }

    show_selected_object_inspector(
        inspector_host,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        canvas.clone(),
    );
}

/// Shows the empty editor sidebar when no editable object is selected.
fn show_empty_inspector(host: &gtk::Box) {
    clear_box_children(host);
    let label = gtk::Label::new(Some("Select a page object"));
    label.set_margin_top(16);
    label.set_margin_start(14);
    label.set_margin_end(14);
    label.set_xalign(0.0);
    label.add_css_class("dim-label");
    host.append(&label);
}

/// Shows the right-side inspector for the selected page object.
fn show_selected_object_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    canvas: gtk::DrawingArea,
) {
    clear_box_children(host);
    let selected_targets = selection_state.borrow().selected_targets().to_vec();
    let Some(primary_target) = selected_targets.first().cloned() else {
        show_empty_inspector(host);
        return;
    };

    let widget_ids = super::selection::selected_widget_ids(&selection_state.borrow());
    if widget_ids.len() > 1 {
        show_multi_object_inspector(
            host,
            state,
            objects,
            selection_state,
            history,
            history_changed,
            objects_changed,
            widget_ids,
            canvas,
        );
        return;
    }

    let object_id = primary_target.widget_id().to_string();
    let object_snapshot = objects.borrow().iter().find(|object| object.id == object_id).cloned();
    let Some(object) = object_snapshot else {
        show_empty_inspector(host);
        return;
    };

    let object_frame = object.frame.clone();
    match object.kind {
        PageObjectKindV1::TextFrame(text_frame) => {
            build_text_frame_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                text_frame,
                canvas,
            );
        }
        _ => {
            let label = gtk::Label::new(Some("No controls for this object yet"));
            label.set_margin_top(16);
            label.set_margin_start(14);
            label.set_margin_end(14);
            label.set_xalign(0.0);
            label.add_css_class("dim-label");
            host.append(&label);
            host.append(&build_delete_object_button(
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                host.clone(),
                canvas,
            ));
        }
    }
}

/// Shows a selection-aware inspector for more than one selected top-level widget.
fn show_multi_object_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    widget_ids: Vec<String>,
    canvas: gtk::DrawingArea,
) {
    let selected_objects = {
        let objects = objects.borrow();
        widget_ids
            .iter()
            .filter_map(|widget_id| objects.iter().find(|object| object.id == *widget_id).cloned())
            .collect::<Vec<_>>()
    };
    if selected_objects.is_empty() {
        show_empty_inspector(host);
        return;
    }

    let frames = selected_objects
        .iter()
        .map(|object| object.frame.clone())
        .collect::<Vec<_>>();
    let x_state = SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.to_top_left_rect().x)))
            .collect::<Vec<_>>(),
    );
    let y_state = SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.to_top_left_rect().y)))
            .collect::<Vec<_>>(),
    );
    let width_state = SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.width)))
            .collect::<Vec<_>>(),
    );
    let height_state = SelectionPropertyStateV1::from_values(
        &frames
            .iter()
            .map(|frame| Some(length_to_points(frame.height)))
            .collect::<Vec<_>>(),
    );

    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    scroller.set_child(Some(&root));

    let title = gtk::Label::new(Some("Multiple Widgets"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let count = gtk::Label::new(Some(&format!("{} widgets selected", selected_objects.len())));
    count.set_xalign(0.0);
    count.add_css_class("dim-label");
    root.append(&count);

    let x_objects = objects.clone();
    let x_history = history.clone();
    let x_history_changed = history_changed.clone();
    let x_objects_changed = objects_changed.clone();
    let x_widget_ids = widget_ids.clone();
    let x_canvas = canvas.clone();
    root.append(&field_label("X"));
    root.append(&build_multi_value_entry(x_state, move |value| {
        update_multi_widget_frames(
            &x_objects,
            &x_history,
            &x_history_changed,
            &x_objects_changed,
            &x_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                PageFrameV1::from_top_left_rect_with_origin(
                    RectV1::new(
                        LengthV1::points(value),
                        rect.y,
                        rect.width,
                        rect.height,
                    ),
                    frame.origin,
                )
            },
        );
        x_canvas.queue_draw();
    }));

    let y_objects = objects.clone();
    let y_history = history.clone();
    let y_history_changed = history_changed.clone();
    let y_objects_changed = objects_changed.clone();
    let y_widget_ids = widget_ids.clone();
    let y_canvas = canvas.clone();
    root.append(&field_label("Y"));
    root.append(&build_multi_value_entry(y_state, move |value| {
        update_multi_widget_frames(
            &y_objects,
            &y_history,
            &y_history_changed,
            &y_objects_changed,
            &y_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                PageFrameV1::from_top_left_rect_with_origin(
                    RectV1::new(
                        rect.x,
                        LengthV1::points(value),
                        rect.width,
                        rect.height,
                    ),
                    frame.origin,
                )
            },
        );
        y_canvas.queue_draw();
    }));

    let width_objects = objects.clone();
    let width_history = history.clone();
    let width_history_changed = history_changed.clone();
    let width_objects_changed = objects_changed.clone();
    let width_widget_ids = widget_ids.clone();
    let width_canvas = canvas.clone();
    root.append(&field_label("Width"));
    root.append(&build_multi_value_entry(width_state, move |value| {
        update_multi_widget_frames(
            &width_objects,
            &width_history,
            &width_history_changed,
            &width_objects_changed,
            &width_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                PageFrameV1::from_top_left_rect_with_origin(
                    RectV1::new(rect.x, rect.y, LengthV1::points(value), rect.height),
                    frame.origin,
                )
            },
        );
        width_canvas.queue_draw();
    }));

    let height_objects = objects.clone();
    let height_history = history.clone();
    let height_history_changed = history_changed.clone();
    let height_objects_changed = objects_changed.clone();
    let height_widget_ids = widget_ids.clone();
    let height_canvas = canvas.clone();
    root.append(&field_label("Height"));
    root.append(&build_multi_value_entry(height_state, move |value| {
        update_multi_widget_frames(
            &height_objects,
            &height_history,
            &height_history_changed,
            &height_objects_changed,
            &height_widget_ids,
            |frame| {
                let rect = frame.to_top_left_rect();
                PageFrameV1::from_top_left_rect_with_origin(
                    RectV1::new(rect.x, rect.y, rect.width, LengthV1::points(value)),
                    frame.origin,
                )
            },
        );
        height_canvas.queue_draw();
    }));

    content.append(&scroller);
    content.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    host.append(&content);
}

/// Builds one numeric entry row that can display exact or mixed values.
fn build_multi_value_entry(
    state: SelectionPropertyStateV1<f64>,
    on_changed: impl Fn(f64) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) => {
            entry.set_text(&format!("{value:.2}"));
        }
        SelectionPropertyStateV1::Mixed => {
            entry.set_placeholder_text(Some("varies"));
        }
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let text = entry.text();
        let Ok(value) = text.parse::<f64>() else {
            return;
        };
        on_changed(value);
    });
    entry
}

/// Applies one geometry change across all selected widgets.
fn update_multi_widget_frames(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    widget_ids: &[String],
    update: impl Fn(&PageFrameV1) -> PageFrameV1 + Clone,
) {
    let mut edits = Vec::new();
    {
        let objects_snapshot = objects.borrow();
        for widget_id in widget_ids {
            let Some(object) = objects_snapshot.iter().find(|object| object.id == *widget_id)
            else {
                continue;
            };
            let before = object.frame.clone();
            let after = update(&before);
            if before != after {
                edits.push((object.page_id.clone(), object.id.clone(), before, after));
            }
        }
    }

    if edits.is_empty() {
        return;
    }

    for (page_id, object_id, before, after) in edits {
        set_object_frame(objects, &object_id, after.clone());
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateObjectFrame {
                page_id,
                object_id,
                before,
                after,
            },
        );
    }
    objects_changed();
}

/// Builds the text/date frame inspector controls.
fn build_text_frame_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    text_frame: TextFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    let content = gtk::Box::new(gtk::Orientation::Vertical, 0);
    content.set_vexpand(true);

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Automatic);
    scroller.set_vexpand(true);
    let root = gtk::Box::new(gtk::Orientation::Vertical, 10);
    root.set_margin_top(14);
    root.set_margin_bottom(14);
    root.set_margin_start(14);
    root.set_margin_end(14);
    scroller.set_child(Some(&root));

    let title = gtk::Label::new(Some("Text Frame"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    root.append(&title);

    let geometry_object_id = object_id.clone();
    let geometry_objects = objects.clone();
    let geometry_history = history.clone();
    let geometry_history_changed = history_changed.clone();
    let geometry_objects_changed = objects_changed.clone();
    let geometry_canvas = canvas.clone();
    root.append(&geometry_controls::build(
        &object_frame,
        MIN_OBJECT_SIZE_PT,
        move |frame| {
            update_object_frame_from_inspector(
                &geometry_objects,
                &geometry_history,
                &geometry_history_changed,
                &geometry_objects_changed,
                &geometry_object_id,
                frame,
            );
            geometry_canvas.queue_draw();
        },
    ));

    if let Some(format) = generated_date_format(&text_frame) {
        append_date_format_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            format,
            canvas.clone(),
        );
    } else {
        append_literal_text_controls(
            &root,
            objects.clone(),
            history.clone(),
            history_changed.clone(),
            objects_changed.clone(),
            object_id.clone(),
            &text_frame,
            canvas.clone(),
        );
    }

    append_font_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &text_frame.style,
        canvas.clone(),
    );
    append_color_button_row(
        &root,
        "Font Color",
        &text_frame.style.color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.style.color = value,
    );
    append_optional_color_button_row(
        &root,
        "Background Color",
        text_frame.background_color.as_deref().unwrap_or(""),
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.background_color = value,
    );
    append_border_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        text_frame.border,
        canvas.clone(),
    );

    content.append(&scroller);
    content.append(&build_delete_object_button(
        state,
        objects,
        selection_state,
        history,
        history_changed,
        objects_changed,
        host.clone(),
        canvas,
    ));
    host.append(&content);
}

/// Appends text content controls for literal text frames.
fn append_literal_text_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    text_frame: &TextFrameObjectV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Text"));
    let entry = gtk::Entry::new();
    entry.set_text(&editable_text_value(text_frame));
    entry.connect_changed(move |entry| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.runs = vec![TextRunV1::Literal {
                    value: entry.text().to_string(),
                }];
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
}

/// Appends date format controls for generated date frames.
fn append_date_format_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    format: String,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Date Format"));
    let entry = gtk::Entry::new();
    entry.set_text(&format);
    let error = gtk::Label::new(None);
    error.set_xalign(0.0);
    error.add_css_class("page-layout-validation-error");
    let error_for_change = error.clone();
    entry.connect_changed(move |entry| {
        let format = entry.text().to_string();
        if !date_format_is_valid(&format) {
            error_for_change.set_text("Invalid date format");
            return;
        }

        error_for_change.set_text("");
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                if let Some(TextRunV1::GeneratedDate {
                    format: saved_format,
                }) = frame
                    .runs
                    .iter_mut()
                    .find(|run| matches!(run, TextRunV1::GeneratedDate { .. }))
                {
                    *saved_format = Some(format.clone());
                }
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
    root.append(&error);
}

/// Appends font family, size, style, and alignment controls.
fn append_font_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    style: &TextStyleV1,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Font"));
    let font = gtk::ComboBoxText::new();
    for font_name in ["Sans", "Serif", "Monospace"] {
        font.append(Some(font_name), font_name);
    }
    font.set_active_id(Some(&style.font_family));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        font.connect_changed(move |font| {
            if let Some(font_family) = font.active_id() {
                update_text_frame(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    |frame| {
                        frame.style.font_family = font_family.to_string();
                    },
                );
                canvas.queue_draw();
            }
        });
    }
    root.append(&font);

    root.append(&field_label("Size"));
    let size = gtk::SpinButton::with_range(1.0, 144.0, 1.0);
    size.set_value(length_to_points(style.font_size));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        size.connect_value_changed(move |size| {
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.style.font_size = LengthV1::points(size.value());
                },
            );
            canvas.queue_draw();
        });
    }
    root.append(&size);

    let style_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let bold = gtk::ToggleButton::with_label("B");
    bold.set_active(style.bold);
    let italic = gtk::ToggleButton::with_label("I");
    italic.set_active(style.italic);
    let underline = gtk::ToggleButton::with_label("U");
    underline.set_active(style.underline);
    connect_style_toggle(
        &bold,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.bold = value;
        },
    );
    connect_style_toggle(
        &italic,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.italic = value;
        },
    );
    connect_style_toggle(
        &underline,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| {
            frame.style.underline = value;
        },
    );
    style_row.append(&bold);
    style_row.append(&italic);
    style_row.append(&underline);
    root.append(&field_label("Style"));
    root.append(&style_row);

    root.append(&field_label("Alignment"));
    let align_row = build_alignment_controls(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        style.alignment,
        canvas,
    );
    root.append(&align_row);
}

/// Builds mutually-exclusive icon buttons for text alignment.
fn build_alignment_controls(
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selected_alignment: TextAlignmentV1,
    canvas: gtk::DrawingArea,
) -> gtk::Box {
    let align_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let buttons = Rc::new(vec![
        alignment_button(
            "format-justify-left-symbolic",
            "Align left",
            selected_alignment == TextAlignmentV1::Left,
        ),
        alignment_button(
            "format-justify-center-symbolic",
            "Align center",
            selected_alignment == TextAlignmentV1::Center,
        ),
        alignment_button(
            "format-justify-right-symbolic",
            "Align right",
            selected_alignment == TextAlignmentV1::Right,
        ),
    ]);

    for (index, alignment) in [
        TextAlignmentV1::Left,
        TextAlignmentV1::Center,
        TextAlignmentV1::Right,
    ]
    .into_iter()
    .enumerate()
    {
        let button = buttons[index].clone();
        let buttons_for_click = buttons.clone();
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        button.connect_clicked(move |_| {
            for (button_index, button) in buttons_for_click.iter().enumerate() {
                button.set_active(button_index == index);
            }
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.style.alignment = alignment;
                },
            );
            canvas.queue_draw();
        });
        align_row.append(&button);
    }

    align_row
}

/// Builds one icon-only text alignment button.
fn alignment_button(icon_name: &str, tooltip: &str, active: bool) -> gtk::ToggleButton {
    let button = gtk::ToggleButton::new();
    button.set_child(Some(&gtk::Image::from_icon_name(icon_name)));
    button.set_tooltip_text(Some(tooltip));
    button.set_active(active);
    button
}

/// Appends a required color swatch row.
fn append_color_button_row<F>(
    root: &gtk::Box,
    label: &str,
    value: &str,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TextFrameObjectV1, String) + 'static,
{
    let row = inspector_setting_row(label);
    let button = gtk::ColorButton::new();
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, value.clone()),
        );
        canvas.queue_draw();
    });
    row.append(&button);
    root.append(&row);
}

/// Appends an optional color swatch row where choosing a swatch enables the color.
fn append_optional_color_button_row<F>(
    root: &gtk::Box,
    label: &str,
    value: &str,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TextFrameObjectV1, Option<String>) + 'static,
{
    let row = inspector_setting_row(label);
    let button = gtk::ColorButton::new();
    let initial_color = if value.trim().is_empty() {
        "#ffffff"
    } else {
        value
    };
    button.set_rgba(&rgba_from_hex(initial_color));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, Some(value.clone())),
        );
        canvas.queue_draw();
    });
    row.append(&button);
    root.append(&row);
}

/// Appends controls for toggling and styling a text frame border.
fn append_border_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    border: Option<StrokeV1>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Border"));
    let enabled = gtk::CheckButton::with_label("Show border");
    enabled.set_active(border.is_some());
    let color = gtk::Entry::new();
    color.set_text(
        border
            .as_ref()
            .map(|border| border.color.as_str())
            .unwrap_or("#000000"),
    );
    let width = gtk::SpinButton::with_range(0.5, 12.0, 0.5);
    width.set_value(
        border
            .as_ref()
            .map(|border| length_to_points(border.width))
            .unwrap_or(1.0),
    );
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let color = color.clone();
        let width = width.clone();
        enabled.connect_toggled(move |enabled| {
            update_text_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.border = if enabled.is_active() {
                        let mut border = StrokeV1::default();
                        border.color = color.text().to_string();
                        border.width = LengthV1::points(width.value());
                        Some(border)
                    } else {
                        None
                    };
                },
            );
            canvas.queue_draw();
        });
    }
    connect_border_change(
        &color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        width.clone(),
    );
    connect_border_width_change(
        &width,
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        canvas,
        color.clone(),
    );
    root.append(&enabled);
    root.append(&color);
    root.append(&width);
}

/// Connects a style toggle to one boolean text frame style field.
fn connect_style_toggle<F>(
    button: &gtk::ToggleButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TextFrameObjectV1, bool) + 'static,
{
    button.connect_toggled(move |button| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| apply(frame, button.is_active()),
        );
        canvas.queue_draw();
    });
}

/// Connects the border color entry to the selected text frame border.
fn connect_border_change(
    entry: &gtk::Entry,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    width: gtk::SpinButton,
) {
    entry.connect_changed(move |entry| {
        let value = entry.text().to_string();
        if parse_hex_color(&value).is_none() {
            return;
        }
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.color = value.clone();
                border.width = LengthV1::points(width.value());
            },
        );
        canvas.queue_draw();
    });
}

/// Connects the border width control to the selected text frame border.
fn connect_border_width_change(
    width: &gtk::SpinButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    color: gtk::Entry,
) {
    width.connect_value_changed(move |width| {
        update_text_frame(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                let border = frame.border.get_or_insert_with(StrokeV1::default);
                border.width = LengthV1::points(width.value());
                if parse_hex_color(color.text().as_str()).is_some() {
                    border.color = color.text().to_string();
                }
            },
        );
        canvas.queue_draw();
    });
}

/// Updates one selected text frame and records a reversible text-frame edit.
fn update_text_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let edit = update_text_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateTextFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected text frame and returns the before/after snapshots if it changed.
fn update_text_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, TextFrameObjectV1, TextFrameObjectV1)>
where
    F: FnOnce(&mut TextFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::TextFrame(text_frame) = &mut object.kind {
        let before = text_frame.clone();
        update(text_frame);
        if before != *text_frame {
            return Some((page_id, before, text_frame.clone()));
        }
    }
    None
}

/// Builds the destructive footer button that removes the currently selected page object.
fn build_delete_object_button(
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    inspector_host: gtk::Box,
    canvas: gtk::DrawingArea,
) -> gtk::Button {
    let button = gtk::Button::with_label("Delete Widget");
    button.set_margin_top(10);
    button.set_margin_bottom(14);
    button.set_margin_start(14);
    button.set_margin_end(14);
    button.add_css_class("destructive-action");
    button.connect_clicked(move |_| {
        if delete_selected_object(
            &state,
            &objects,
            &selection_state,
            &history,
            &history_changed,
            &objects_changed,
            &inspector_host,
        ) {
            canvas.queue_draw();
        }
    });
    button
}

/// Deletes the selected page object and clears inspector state when a deletion occurred.
fn delete_selected_object(
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    inspector_host: &gtk::Box,
) -> bool {
    let _ = selection_state;
    let selected_object_id = { state.borrow().selected_object_id.clone() };
    let Some(selected_object_id) = selected_object_id else {
        return false;
    };

    let removed = remove_object_by_id(objects, &selected_object_id);
    let deleted = removed.is_some();

    /*
     * The inspector is tied to the active selection, so keep the visual state
     * and object list in sync immediately after deletion.
     */
    if deleted {
        let (index, object) = removed.expect("removed object should exist when deleted is true");
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::DeleteObject {
                page_id: object.page_id.clone(),
                object,
                index,
            },
        );
        objects_changed();
        state.borrow_mut().selected_object_id = None;
        show_empty_inspector(inspector_host);
    }
    deleted
}

/// Records one completed page edit and publishes the updated undo/redo state.
fn record_page_editor_edit(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    edit: PageEditorEdit,
) {
    history.borrow_mut().record(edit);
    notify_history_changed(history, history_changed);
}

/// Publishes the current local edit-history availability.
fn notify_history_changed(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
) {
    let history = history.borrow();
    history_changed(history.can_undo(), history.can_redo(), history.is_dirty());
}

/// Applies the latest undoable edit to the page editor state.
fn undo_last_page_edit(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    inspector_host: &gtk::Box,
    canvas: &gtk::DrawingArea,
    objects_changed: &Rc<dyn Fn()>,
    history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
) -> bool {
    let undone = history
        .borrow_mut()
        .undo_with(|edit| undo_page_editor_edit(objects, state, edit));
    if undone {
        refresh_selected_object_inspector(
            inspector_host,
            state,
            objects,
            history,
            objects_changed.clone(),
            history_changed.cloned(),
            canvas.clone(),
        );
        if let Some(history_changed) = history_changed {
            notify_history_changed(history, history_changed);
        }
        objects_changed();
    }
    undone
}

/// Reapplies the latest redoable edit to the page editor state.
fn redo_last_page_edit(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    inspector_host: &gtk::Box,
    canvas: &gtk::DrawingArea,
    objects_changed: &Rc<dyn Fn()>,
    history_changed: Option<&Rc<dyn Fn(bool, bool, bool)>>,
) -> bool {
    let redone = history
        .borrow_mut()
        .redo_with(|edit| apply_page_editor_edit(objects, state, edit));
    if redone {
        refresh_selected_object_inspector(
            inspector_host,
            state,
            objects,
            history,
            objects_changed.clone(),
            history_changed.cloned(),
            canvas.clone(),
        );
        if let Some(history_changed) = history_changed {
            notify_history_changed(history, history_changed);
        }
        objects_changed();
    }
    redone
}

/// Applies one page-editor edit in its forward direction.
fn apply_page_editor_edit(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    edit: &PageEditorEdit,
) {
    match edit {
        PageEditorEdit::UpdateObjectFrame {
            object_id, after, ..
        } => set_object_frame(objects, object_id, after.clone()),
        PageEditorEdit::UpdateTextFrame {
            object_id, after, ..
        } => set_text_frame_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::DeleteObject { object, .. } => {
            remove_object_by_id(objects, &object.id);
            if state.borrow().selected_object_id.as_deref() == Some(object.id.as_str()) {
                state.borrow_mut().selected_object_id = None;
            }
        }
    }
}

/// Applies one page-editor edit in its reverse direction.
fn undo_page_editor_edit(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    edit: &PageEditorEdit,
) {
    match edit {
        PageEditorEdit::UpdateObjectFrame {
            object_id, before, ..
        } => set_object_frame(objects, object_id, before.clone()),
        PageEditorEdit::UpdateTextFrame {
            object_id, before, ..
        } => set_text_frame_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::DeleteObject { object, index, .. } => {
            insert_object_at(objects, object.clone(), *index);
            state.borrow_mut().selected_object_id = Some(object.id.clone());
        }
    }
}

/// Rebuilds the selected-object inspector after undo/redo changes object state.
fn refresh_selected_object_inspector(
    inspector_host: &gtk::Box,
    state: &Rc<RefCell<EditorViewportState>>,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    objects_changed: Rc<dyn Fn()>,
    history_changed: Option<Rc<dyn Fn(bool, bool, bool)>>,
    canvas: gtk::DrawingArea,
) {
    let selected_object_id = state.borrow().selected_object_id.clone();
    if let Some(selected_object_id) = selected_object_id.as_deref() {
        let selected_exists = objects
            .borrow()
            .iter()
            .any(|object| object.id == selected_object_id);
        if selected_exists {
            let mut selection_state = SelectionStateV1::new();
            selection_state.replace(SelectionTargetV1::Widget {
                widget_id: selected_object_id.to_string(),
            });
            let history_changed = history_changed.unwrap_or_else(|| Rc::new(|_, _, _| {}));
            show_selected_object_inspector(
                inspector_host,
                state.clone(),
                objects.clone(),
                Rc::new(RefCell::new(selection_state)),
                history.clone(),
                history_changed,
                objects_changed,
                canvas,
            );
            return;
        }
    }

    state.borrow_mut().selected_object_id = None;
    show_empty_inspector(inspector_host);
}

/// Removes one page object by ID while preserving the data needed to undo deletion.
fn remove_object_by_id(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
) -> Option<(usize, PageObjectV1)> {
    let mut objects = objects.borrow_mut();
    let index = objects.iter().position(|object| object.id == object_id)?;
    Some((index, objects.remove(index)))
}

/// Inserts an object at its original index, clamping when the object list has changed.
fn insert_object_at(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object: PageObjectV1, index: usize) {
    let mut objects = objects.borrow_mut();
    let insert_index = index.min(objects.len());
    objects.insert(insert_index, object);
}

/// Returns a cloned frame for one object.
fn object_frame(objects: &[PageObjectV1], object_id: &str) -> Option<PageFrameV1> {
    objects
        .iter()
        .find(|object| object.id == object_id)
        .map(|object| object.frame.clone())
}

/// Returns the owning page ID for one object.
fn object_page_id(objects: &[PageObjectV1], object_id: &str) -> Option<String> {
    objects
        .iter()
        .find(|object| object.id == object_id)
        .map(|object| object.page_id.clone())
}

/// Replaces a page object's saved frame.
fn set_object_frame(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, frame: PageFrameV1) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
        object.frame = frame;
    }
}

/// Replaces the text-frame payload for one object when it is still a text frame.
fn set_text_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    text_frame: TextFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::TextFrame(saved_text_frame) = &mut object.kind {
        *saved_text_frame = text_frame;
    }
}

/// Returns the stored date format for generated date frames.
fn generated_date_format(text_frame: &TextFrameObjectV1) -> Option<String> {
    text_frame.runs.iter().find_map(|run| match run {
        TextRunV1::GeneratedDate { format } => Some(
            format
                .clone()
                .unwrap_or_else(|| "%Y-%m-%d %H:%M".to_string()),
        ),
        _ => None,
    })
}

/// Returns the editable text for a text frame, flattening generated values to labels.
fn editable_text_value(text_frame: &TextFrameObjectV1) -> String {
    text_frame
        .runs
        .iter()
        .map(|run| match run {
            TextRunV1::Literal { value } => value.clone(),
            TextRunV1::ReportTitle => "Report Title".to_string(),
            TextRunV1::GeneratedDate { .. } => "Generated Date".to_string(),
            TextRunV1::PageNumber => "Page Number".to_string(),
        })
        .collect()
}

/// Validates a generated date format before saving it into the page object.
fn date_format_is_valid(format: &str) -> bool {
    gtk::glib::DateTime::now_local()
        .and_then(|date_time| date_time.format(format))
        .is_ok()
}

/// Builds a compact left-aligned field label for the editor sidebar.
fn field_label(label: &str) -> gtk::Label {
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.add_css_class("caption");
    label
}

/// Builds a sidebar setting row with label text on the left and a control on the right.
fn inspector_setting_row(label: &str) -> gtk::Box {
    let row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let label = gtk::Label::new(Some(label));
    label.set_xalign(0.0);
    label.set_hexpand(true);
    row.append(&label);
    row
}

/// Removes all children from a GTK box.
fn clear_box_children(container: &gtk::Box) {
    while let Some(child) = container.first_child() {
        container.remove(&child);
    }
}

/// Selects the next hit-tested object at the provided screen coordinate.
fn select_object_at(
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
fn hit_test_objects(objects: &[PageObjectV1], page_x: f64, page_y: f64) -> Vec<&PageObjectV1> {
    let mut hits: Vec<&PageObjectV1> = objects
        .iter()
        .filter(|object| {
            object.visible
                && rect_contains_point(&rect_to_points(&object.top_left_rect()), page_x, page_y)
        })
        .collect();

    // Higher z-index values render later, so they should be selected first.
    hits.sort_by(|a, b| b.z_index.cmp(&a.z_index).then_with(|| a.id.cmp(&b.id)));
    hits
}

/// Returns the drag mode for a selected object at a page coordinate.
fn selected_object_drag_mode(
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
fn selected_object_interaction(
    objects: &[PageObjectV1],
    selected_object_id: &str,
    page_x: f64,
    page_y: f64,
    zoom: f64,
) -> Option<ObjectDragMode> {
    let object = objects
        .iter()
        .find(|object| object.id == selected_object_id && object.visible)?;
    selected_object_drag_mode(
        &rect_to_points(&object.top_left_rect()),
        page_x,
        page_y,
        zoom,
    )
}

/// Returns the selected resize handle under a page coordinate.
fn selected_resize_handle(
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
fn resize_handle_centers(rect: &PointRect) -> [(ResizeHandle, f64, f64); 8] {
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
fn handle_size_points(zoom: f64) -> f64 {
    HANDLE_SIZE_PX / zoom.max(MIN_ZOOM)
}

/// Applies a move or resize drag delta to an original object rectangle.
fn transformed_drag_rect(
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

/// Resizes a rectangle from one of its resize handles while preserving minimum dimensions.
fn resized_rect(handle: ResizeHandle, original: &PointRect, dx: f64, dy: f64) -> PointRect {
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
fn update_object_frame_from_drag(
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

/// Updates one object's frame from inspector controls and records one reversible edit.
fn update_object_frame_from_inspector(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    frame: PageFrameV1,
) {
    let objects_snapshot = objects.borrow();
    let Some(before) = object_frame(&objects_snapshot, object_id) else {
        return;
    };
    let Some(page_id) = object_page_id(&objects_snapshot, object_id) else {
        return;
    };
    drop(objects_snapshot);

    if before == frame {
        return;
    }

    set_object_frame(objects, object_id, frame.clone());
    record_page_editor_edit(
        history,
        history_changed,
        PageEditorEdit::UpdateObjectFrame {
            page_id,
            object_id: object_id.to_string(),
            before,
            after: frame,
        },
    );
    objects_changed();
}

/// Returns cursor names for a drag mode, ordered by preferred platform name.
fn cursor_names_for_drag_mode(mode: ObjectDragMode) -> &'static [&'static str] {
    match mode {
        ObjectDragMode::Move => &["move", "all-scroll"],
        ObjectDragMode::Resize(ResizeHandle::North | ResizeHandle::South) => {
            &["ns-resize", "row-resize"]
        }
        ObjectDragMode::Resize(ResizeHandle::East | ResizeHandle::West) => {
            &["ew-resize", "col-resize"]
        }
        ObjectDragMode::Resize(ResizeHandle::NorthWest | ResizeHandle::SouthEast) => {
            &["nwse-resize", "size_fdiag"]
        }
        ObjectDragMode::Resize(ResizeHandle::NorthEast | ResizeHandle::SouthWest) => {
            &["nesw-resize", "size_bdiag"]
        }
    }
}

/// Applies the first available cursor from a platform-specific list.
fn set_cursor_from_names(widget: &gtk::Widget, names: Option<&[&str]>) {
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
fn rect_contains_point(rect: &PointRect, x: f64, y: f64) -> bool {
    x >= rect.x && x <= rect.x + rect.width && y >= rect.y && y <= rect.y + rect.height
}

/// Applies or clears the cursor used while the user is panning the editor.
fn set_pan_cursor(widget: &impl IsA<gtk::Widget>, active: bool) {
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

/// Stores an object rectangle converted to page points.
#[derive(Clone, Copy, Debug, PartialEq)]
struct PointRect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

/// Converts an object rectangle into point coordinates.
fn rect_to_points(rect: &RectV1) -> PointRect {
    PointRect {
        x: length_to_points(rect.x),
        y: length_to_points(rect.y),
        width: length_to_points(rect.width),
        height: length_to_points(rect.height),
    }
}

/// Converts a point-space editor rectangle back into a stored layout rectangle.
fn rect_from_points(rect: &PointRect) -> RectV1 {
    RectV1::new(
        LengthV1::points(rect.x),
        LengthV1::points(rect.y),
        LengthV1::points(rect.width),
        LengthV1::points(rect.height),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{LengthV1, PageObjectKindV1, TextFrameObjectV1};

    /// Builds a minimal visible page object for editor hit-testing tests.
    fn test_object(id: &str, z_index: i32, bounds: RectV1) -> PageObjectV1 {
        let mut object = PageObjectV1::new(
            id.to_string(),
            "page-1".to_string(),
            bounds,
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(id.to_string())),
        );
        object.z_index = z_index;
        object
    }

    /// Creates a point-backed rectangle so tests can read like page coordinates.
    fn point_rect(x: f64, y: f64, width: f64, height: f64) -> RectV1 {
        RectV1::new(
            LengthV1::points(x),
            LengthV1::points(y),
            LengthV1::points(width),
            LengthV1::points(height),
        )
    }

    #[test]
    fn hit_test_objects_returns_topmost_visible_object_first() {
        let objects = vec![
            test_object("bottom", 1, point_rect(10.0, 10.0, 60.0, 60.0)),
            test_object("top", 3, point_rect(20.0, 20.0, 60.0, 60.0)),
            test_object("outside", 9, point_rect(200.0, 200.0, 20.0, 20.0)),
        ];

        /*
         * Both stacked objects contain the click point. The higher z-index is
         * rendered later and should be the first selection candidate.
         */
        let hits = hit_test_objects(&objects, 30.0, 30.0);

        assert_eq!(
            hits.iter()
                .map(|object| object.id.as_str())
                .collect::<Vec<_>>(),
            vec!["top", "bottom"],
            "The editor should hit-test all stacked objects with the visual topmost object first.",
        );
    }

    #[test]
    fn select_object_at_cycles_stacked_objects_when_current_selection_is_hit() {
        let state = Rc::new(RefCell::new(EditorViewportState::new(612.0, 792.0)));
        state.borrow_mut().selected_object_id = Some("top".to_string());
        let objects = vec![
            test_object("bottom", 1, point_rect(10.0, 10.0, 60.0, 60.0)),
            test_object("top", 3, point_rect(20.0, 20.0, 60.0, 60.0)),
        ];

        /*
         * The current selection is one of the hit objects, so repeated clicks
         * on the same stacked area must advance to the next candidate.
         */
        select_object_at(&state, &objects, 30.0, 30.0);

        assert_eq!(
            state.borrow().selected_object_id.as_deref(),
            Some("bottom"),
            "The editor should cycle to the next stacked object when clicking through a stack.",
        );
    }

    #[test]
    fn select_object_at_replaces_selection_when_current_selection_is_not_hit() {
        let state = Rc::new(RefCell::new(EditorViewportState::new(612.0, 792.0)));
        state.borrow_mut().selected_object_id = Some("elsewhere".to_string());
        let objects = vec![
            test_object("first-hit", 2, point_rect(10.0, 10.0, 60.0, 60.0)),
            test_object("elsewhere", 8, point_rect(200.0, 200.0, 20.0, 20.0)),
        ];

        /*
         * Existing selection should not matter when it is outside the hit
         * stack. The first hit-tested object becomes active.
         */
        select_object_at(&state, &objects, 20.0, 20.0);

        assert_eq!(
            state.borrow().selected_object_id.as_deref(),
            Some("first-hit"),
            "The editor should replace a non-hit current selection with the first object under the pointer.",
        );
    }
}
