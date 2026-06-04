use std::cell::{Cell, RefCell};
use std::collections::{BTreeSet, HashMap};
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::OnceLock;

use image::{DynamicImage, ImageFormat, RgbaImage, imageops::FilterType};
use relm4::gtk;
use relm4::gtk::prelude::*;

use super::WorkspaceInput;
use super::geometry_controls;
use super::layout_adapter::{PageSetSummary, length_to_points, page_size_points};
use super::render_plan::{paginate_query_table_columns, query_table_page_count};
use super::selection::{SelectionPropertyStateV1, SelectionStateV1, SelectionTargetV1};
use super::widget_tree::{self, PageWidgetCreationKindV1};
use crate::app_settings::TableTextStylePreference;
use crate::image_support::{
    decode_image_bytes, decoded_image_to_cairo_surface, fit_image_to_frame, file_name_for_path,
    get_available_standard_sizes, get_default_resize_preset, get_image_display_path,
    get_image_dimensions, get_preset_dimensions, guess_image_mime_type, image_source_hash,
    resolve_image_source,
};
use crate::state::{
    CurrentDateObjectV1, DEFAULT_EDIT_HISTORY_LIMIT, EditHistory, ImageFrameObjectV1,
    ImageFitModeV1, ImageLinkPathKindV1, ImageSourceV1, LengthUnitV1, LengthV1, LineObjectV1,
    PageFrameV1, PageLayoutEdit, PageObjectKindV1, PageObjectV1, PageSetupV1,
    QueryTableColumnV1, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1, ReportAttachmentKindV1,
    ReportAttachmentV1, ReportAttachmentsV1, ReportAssetsV1, StrokeV1, TextAlignmentV1,
    TextFrameObjectV1, TextOverflowModeV1, TextRenderContextV1, TextRunV1, TextStyleV1,
};
use crate::state::FrameOriginV1;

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
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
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
    let assets = page_set.assets.clone();
    let query_result_column_names_by_query_name =
        page_set.query_result_column_names_by_query_name.clone();
    let page = build_editor_page(
        page_set,
        report_id,
        report_title.to_string(),
        behavior_state,
        &widget_tree_host,
        &inspector_host,
        assets,
        query_result_column_names_by_query_name,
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

/// Requests that the currently active page editor redraw its viewport.
pub(super) fn queue_active_page_editor_redraw() {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        if let Some(editor) = active_editor.borrow().as_ref() {
            editor.redraw();
        }
    });
}

/// Builds a drawing area that renders one editable logical page template.
fn build_editor_page(
    page_set: PageSetSummary,
    report_id: u64,
    report_title: String,
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    assets: Rc<RefCell<ReportAssetsV1>>,
    query_result_column_names_by_query_name: HashMap<String, Vec<String>>,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
) -> gtk::DrawingArea {
    let attachments = page_set.attachments.clone();
    let report_file_path = page_set.report_file_path.clone();
    let query_result_column_names = page_set.query_result_column_names.clone();
    let query_result_column_names_by_query_name =
        query_result_column_names_by_query_name.clone();
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let state = Rc::new(RefCell::new(EditorViewportState::new(
        page_set.setup.clone(),
        page_width,
        page_height,
    )));
    let objects = Rc::new(RefCell::new(page_set.objects));
    let selection_state = Rc::new(RefCell::new(SelectionStateV1::new()));
    let assets_changed: Rc<dyn Fn()> = {
        let assets = assets.clone();
        let input_sender = input_sender.clone();
        Rc::new(move || {
            input_sender.emit(WorkspaceInput::PageAssetsChanged {
                report_id,
                assets: assets.borrow().clone(),
            });
        })
    };
    let attachments_changed: Rc<dyn Fn()> = {
        let attachments = attachments.clone();
        let input_sender = input_sender.clone();
        Rc::new(move || {
            input_sender.emit(WorkspaceInput::PageAttachmentsChanged {
                report_id,
                attachments: attachments.borrow().clone(),
            });
        })
    };
    let expanded_widget_ids = Rc::new(RefCell::new(
        objects
            .borrow()
            .iter()
            .filter(|object| matches!(object.kind, PageObjectKindV1::QueryTable(_)))
            .map(|object| object.id.clone())
            .collect::<BTreeSet<_>>(),
    ));
    let page_id = page_set.page_id.clone();
    let page_id_for_objects_changed = page_id.clone();
    let objects_changed: Rc<dyn Fn()> = Rc::new({
        let objects = objects.clone();
        move || on_objects_changed(page_id_for_objects_changed.clone(), objects.borrow().clone())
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
        let assets = assets.clone();
        let attachments = attachments.clone();
        let report_file_path = report_file_path.clone();
        let report_title = report_title.clone();
        let behavior_state = behavior_state.clone();
        area.set_draw_func(move |_, context, width, height| {
            let assets = assets.borrow();
            let attachments = attachments.borrow();
            draw_editor_view(
                context,
                width,
                height,
                &state,
                &objects.borrow(),
                &assets,
                &attachments,
                report_file_path.as_deref(),
                &report_title,
                &behavior_state.borrow(),
            );
        });
    }

    let refresh_sidebars = {
        let assets = assets.clone();
        let assets_changed = assets_changed.clone();
        let widget_tree_host = widget_tree_host.clone();
        let inspector_host = inspector_host.clone();
        let objects = objects.clone();
        let selection_state = selection_state.clone();
        let expanded_widget_ids = expanded_widget_ids.clone();
        let state = state.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let attachments = attachments.clone();
        let attachments_changed = attachments_changed.clone();
        let report_file_path = report_file_path.clone();
        let query_result_column_names = query_result_column_names.clone();
        let query_result_column_names_by_query_name =
            query_result_column_names_by_query_name.clone();
        let area = area.clone();
        let page_id = page_id.clone();
        let report_title = report_title.clone();
        Rc::new(move || {
            refresh_editor_sidebars(
                &widget_tree_host,
                &inspector_host,
                &objects,
                &selection_state,
                &assets,
                &attachments,
                &assets_changed,
                &attachments_changed,
                &expanded_widget_ids,
                &state,
                &history,
                &history_changed,
                &objects_changed,
                &area,
                page_id.clone(),
                report_file_path.clone(),
                query_result_column_names.clone(),
                query_result_column_names_by_query_name.clone(),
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
        behavior_state.clone(),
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
        assets.clone(),
        attachments.clone(),
        report_file_path.clone(),
        assets_changed.clone(),
        attachments_changed.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_sidebars.clone(),
    );
    install_right_button_pan(&area, state.clone());
    refresh_sidebars();
    register_active_page_editor(
        report_id,
        report_file_path.clone(),
        &area,
        state,
        objects,
        assets,
        attachments,
        assets_changed,
        attachments_changed,
        history,
        history_changed,
        objects_changed,
        inspector_host.clone(),
    );

    area
}

/// Stores the current editor viewport transform and selected object.
struct EditorViewportState {
    page_setup: PageSetupV1,
    page_width: f64,
    page_height: f64,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    fit_initialized: bool,
    selected_object_id: Option<String>,
    drag_snap_point: Option<(f64, f64)>,
}

/// Stores page-set editor behavior toggles that control snapping and guides.
#[derive(Clone, Debug)]
pub(crate) struct EditorBehaviorState {
    /// Enables snapping to the page grid while dragging or resizing.
    pub(crate) snap_to_grid: bool,
    /// Enables snapping to nearby page objects while dragging or resizing.
    pub(crate) snap_to_objects: bool,
    /// Enables snapping to the page margin guides while dragging or resizing.
    pub(crate) snap_to_margins: bool,
    /// Shows the page grid overlay in the editor viewport.
    pub(crate) show_grid_overlay: bool,
}

impl Default for EditorBehaviorState {
    /// Creates a new editor behavior state with all optional helpers disabled.
    fn default() -> Self {
        Self {
            snap_to_grid: false,
            snap_to_objects: false,
            snap_to_margins: false,
            show_grid_overlay: false,
        }
    }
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
    origin: FrameOriginV1,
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
    redraw: Rc<dyn Fn()>,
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

    /// Requests that the page editor canvas redraw itself.
    fn redraw(&self) {
        (self.redraw)();
    }
}

/// Registers the editor instance that shell-level undo/redo commands should target.
fn register_active_page_editor(
    report_id: u64,
    report_file_path: Option<PathBuf>,
    canvas: &gtk::DrawingArea,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    inspector_host: gtk::Box,
) {
    let report_file_path_for_undo = report_file_path.clone();
    let report_file_path_for_redo = report_file_path.clone();
    let canvas_for_undo = canvas.clone();
    let state_for_undo = state.clone();
    let objects_for_undo = objects.clone();
    let history_for_undo = history.clone();
    let history_changed_for_undo = history_changed.clone();
    let objects_changed_for_undo = objects_changed.clone();
    let inspector_for_undo = inspector_host.clone();
    let assets_for_undo = assets.clone();
    let attachments_for_undo = attachments.clone();
    let assets_changed_for_undo = assets_changed.clone();
    let attachments_changed_for_undo = attachments_changed.clone();
    let undo = Rc::new(move || {
        if undo_last_page_edit(
            &history_for_undo,
            &objects_for_undo,
            &state_for_undo,
            &assets_for_undo,
            &attachments_for_undo,
            &assets_changed_for_undo,
            &attachments_changed_for_undo,
            &inspector_for_undo,
            &canvas_for_undo,
            &objects_changed_for_undo,
            report_file_path_for_undo.as_deref(),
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
    let assets_for_redo = assets.clone();
    let attachments_for_redo = attachments.clone();
    let assets_changed_for_redo = assets_changed.clone();
    let attachments_changed_for_redo = attachments_changed.clone();
    let redo = Rc::new(move || {
        if redo_last_page_edit(
            &history,
            &objects,
            &state,
            &assets_for_redo,
            &attachments_for_redo,
            &assets_changed_for_redo,
            &attachments_changed_for_redo,
            &inspector_host,
            &canvas_for_redo,
            &objects_changed_for_redo,
            report_file_path_for_redo.as_deref(),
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
    let redraw = {
        let canvas = canvas.clone();
        Rc::new(move || {
            canvas.queue_draw();
        })
    };

    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor.replace(Some(ActivePageEditor {
            report_id,
            undo,
            redo,
            mark_saved,
            redraw,
        }));
    });
}

impl EditorViewportState {
    /// Creates viewport state for one page-sized editor surface.
    fn new(page_setup: PageSetupV1, page_width: f64, page_height: f64) -> Self {
        Self {
            page_setup,
            page_width,
            page_height,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
        fit_initialized: false,
        selected_object_id: None,
        drag_snap_point: None,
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
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    report_title: &str,
    behavior_state: &EditorBehaviorState,
) {
    let mut state = state.borrow_mut();
    state.fit_page_if_needed(f64::from(width), f64::from(height));
    let zoom = state.zoom;
    let pan_x = state.pan_x;
    let pan_y = state.pan_y;
    let page_width = state.page_width;
    let page_height = state.page_height;
    let page_setup = state.page_setup.clone();
    let selected_object_id = state.selected_object_id.clone();
    let drag_snap_point = state.drag_snap_point;
    let selected_origin_point = selected_object_origin_point(objects, selected_object_id.as_deref());
    drop(state);

    let continuation_pages = page_continuation_count(objects, page_width);
    let page_stride = page_width + CONTINUATION_PAGE_GAP_PX;
    for page_index in 0..continuation_pages {
        let _ = context.save();
        context.translate(pan_x + page_stride * page_index as f64, pan_y);
        context.scale(zoom, zoom);
        draw_page_shell(context, page_width, page_height);
        if behavior_state.show_grid_overlay {
            draw_grid_overlay(context, page_width, page_height, &page_setup);
        }
        draw_margin_guides(context, page_width, page_height, &page_setup);
        draw_page_objects(
            context,
            objects,
            assets,
            attachments,
            report_file_path,
            selected_object_id.as_deref(),
            report_title,
            zoom,
            page_index,
            continuation_pages,
        );
        if page_index == 0 {
            if let Some((snap_x, snap_y)) = drag_snap_point {
                draw_crosshair(context, snap_x, snap_y, zoom);
            } else if let Some((origin_x, origin_y)) = selected_origin_point {
                draw_crosshair(context, origin_x, origin_y, zoom);
            }
        }
        if page_index > 0 {
            context.set_source_rgba(1.0, 1.0, 1.0, 0.26);
            context.rectangle(0.0, 0.0, page_width, page_height);
            let _ = context.fill();
        }
        let _ = context.restore();
    }
}

/// Draws a red origin crosshair on top of the rendered page content.
fn draw_crosshair(context: &gtk::cairo::Context, x: f64, y: f64, zoom: f64) {
    let size = 25.0 / zoom.max(MIN_ZOOM);
    let half = size / 2.0;
    let _ = context.save();
    context.set_source_rgba(0.92, 0.10, 0.12, 0.80);
    context.set_line_width(1.6 / zoom.max(MIN_ZOOM));
    context.move_to(x - half, y);
    context.line_to(x + half, y);
    context.move_to(x, y - half);
    context.line_to(x, y + half);
    let _ = context.stroke();
    let _ = context.restore();
}

/// Returns the selected object's origin point in page coordinates, if one is selected.
fn selected_object_origin_point(
    objects: &[PageObjectV1],
    selected_object_id: Option<&str>,
) -> Option<(f64, f64)> {
    let selected_object_id = selected_object_id?;
    let object = objects.iter().find(|object| object.id == selected_object_id)?;
    Some(frame_origin_point(&object.frame))
}

/// Returns the selected origin point stored in one page frame.
fn frame_origin_point(frame: &PageFrameV1) -> (f64, f64) {
    (length_to_points(frame.x), length_to_points(frame.y))
}

/// Draws a light grid aligned to the page origin and page margins.
fn draw_grid_overlay(
    context: &gtk::cairo::Context,
    page_width: f64,
    page_height: f64,
    setup: &PageSetupV1,
) {
    let step = editor_grid_step_points(setup);
    if step <= 0.0 {
        return;
    }
    let origin_x = length_to_points(setup.margins.left);
    let origin_y = length_to_points(setup.margins.top);
    let line_color = (0.93, 0.94, 0.95, 1.0);
    let _ = context.save();
    context.set_source_rgba(line_color.0, line_color.1, line_color.2, line_color.3);
    context.set_line_width(0.5);

    let mut x = origin_x;
    while x <= page_width {
        context.move_to(x, 0.0);
        context.line_to(x, page_height);
        let _ = context.stroke();
        x += step;
    }
    x = origin_x - step;
    while x >= 0.0 {
        context.move_to(x, 0.0);
        context.line_to(x, page_height);
        let _ = context.stroke();
        x -= step;
    }

    let mut y = origin_y;
    while y <= page_height {
        context.move_to(0.0, y);
        context.line_to(page_width, y);
        let _ = context.stroke();
        y += step;
    }
    y = origin_y - step;
    while y >= 0.0 {
        context.move_to(0.0, y);
        context.line_to(page_width, y);
        let _ = context.stroke();
        y -= step;
    }
    let _ = context.restore();
}

/// Draws thin right-angle guides at the page margins.
fn draw_margin_guides(
    context: &gtk::cairo::Context,
    page_width: f64,
    page_height: f64,
    setup: &PageSetupV1,
) {
    let left = length_to_points(setup.margins.left);
    let top = length_to_points(setup.margins.top);
    let right = (page_width - length_to_points(setup.margins.right)).max(0.0);
    let bottom = (page_height - length_to_points(setup.margins.bottom)).max(0.0);
    let guide = 12.0;
    let _ = context.save();
    context.set_source_rgba(0.35, 0.35, 0.35, 0.9);
    context.set_line_width(0.7);
    for (x, y, horizontal_left, horizontal_right, vertical_top, vertical_bottom) in [
        (left, top, true, false, true, false),
        (right, top, false, true, true, false),
        (left, bottom, true, false, false, true),
        (right, bottom, false, true, false, true),
    ] {
        if horizontal_left {
            context.move_to(x - guide, y);
            context.line_to(x, y);
        }
        if horizontal_right {
            context.move_to(x, y);
            context.line_to(x + guide, y);
        }
        if vertical_top {
            context.move_to(x, y - guide);
            context.line_to(x, y);
        }
        if vertical_bottom {
            context.move_to(x, y);
            context.line_to(x, y + guide);
        }
        let _ = context.stroke();
    }
    let _ = context.restore();
}

/// Returns the active grid spacing in page points for the current paper setup.
fn editor_grid_step_points(setup: &PageSetupV1) -> f64 {
    let step = match &setup.paper_size {
        crate::state::PaperSizeV1::Custom { width, .. } => match width.unit {
            LengthUnitV1::Mm => LengthV1::millimeters(1.0),
            _ => LengthV1::inches(1.0 / 8.0),
        },
        crate::state::PaperSizeV1::Letter => LengthV1::inches(1.0 / 8.0),
    };
    length_to_points(step)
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
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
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
        drag.connect_drag_end(move |_, _, _| {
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
            if undo_last_page_edit(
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
            if redo_last_page_edit(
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
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
    selected_object_id: Option<&str>,
    report_title: &str,
    zoom: f64,
    page_index: usize,
    page_count: usize,
) {
    for object in ordered_page_objects_for_draw(objects, selected_object_id, page_index) {
        let rect = rect_to_points(&object.top_left_rect());
        if let PageObjectKindV1::TextFrame(text_frame) = &object.kind {
            draw_text_frame(context, &rect, text_frame, report_title);
        } else if let PageObjectKindV1::CurrentDate(current_date) = &object.kind {
            draw_current_date(context, &rect, current_date);
        } else if let PageObjectKindV1::ImageFrame(image_frame) = &object.kind {
            draw_image_frame(
                context,
                &rect,
                image_frame,
                assets,
                attachments,
                report_file_path,
            );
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

/// Returns the page objects in the order they should be painted in the editor.
fn ordered_page_objects_for_draw<'a>(
    objects: &'a [PageObjectV1],
    selected_object_id: Option<&str>,
    page_index: usize,
) -> Vec<&'a PageObjectV1> {
    let mut normal = Vec::new();
    let mut selected = Vec::new();
    for object in objects.iter().filter(|object| object.visible) {
        if page_index > 0 && !matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
            continue;
        }
        if selected_object_id == Some(object.id.as_str()) {
            selected.push(object);
        } else {
            normal.push(object);
        }
    }
    normal.extend(selected);
    normal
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

/// Draws one current-date object using its saved font and date format.
fn draw_current_date(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    current_date: &CurrentDateObjectV1,
) {
    draw_current_date_background(context, rect, current_date);
    let text = current_date_text(&current_date.format);
    if text.is_empty() {
        return;
    }

    let _ = context.save();
    if matches!(current_date.overflow, TextOverflowModeV1::Clip) {
        context.rectangle(rect.x, rect.y, rect.width, rect.height);
        context.clip();
    }

    apply_text_style(context, &current_date.style, 1.0);
    let extents = context.text_extents(&text).ok();
    let text_width = extents
        .as_ref()
        .map(|extents| extents.width())
        .unwrap_or(0.0);
    let text_height = extents
        .as_ref()
        .map(|extents| extents.height())
        .unwrap_or(length_to_points(current_date.style.font_size));
    let x = aligned_text_x(rect, text_width, current_date.style.alignment);
    let y = rect.y + ((rect.height - text_height) / 2.0).max(0.0) + text_height;
    context.move_to(x, y);
    let _ = context.show_text(&text);
    if current_date.style.underline {
        context.set_line_width((length_to_points(current_date.style.font_size) / 14.0).max(0.75));
        context.move_to(x, y + 2.0);
        context.line_to(x + text_width, y + 2.0);
        let _ = context.stroke();
    }
    let _ = context.restore();
    draw_current_date_border(context, rect, current_date);
}

/// Draws one image widget in editor coordinates using the embedded asset map.
fn draw_image_frame(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    image_frame: &ImageFrameObjectV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) {
    if let Some(color) = &image_frame.background_color
        && let Some((red, green, blue, _alpha)) = parse_hex_color(color)
    {
        context.set_source_rgb(red, green, blue);
        context.rectangle(rect.x, rect.y, rect.width, rect.height);
        let _ = context.fill();
    }

    let Ok(decoded) = resolve_image_source(&image_frame.source, attachments, report_file_path) else {
        return;
    };
    let Ok(surface) = decoded_image_to_cairo_surface(&decoded) else {
        return;
    };

    let placement = fit_image_to_frame(
        image_frame.fit_mode,
        rect.width,
        rect.height,
        decoded.width,
        decoded.height,
    );
    if placement.width <= 0.0 || placement.height <= 0.0 {
        return;
    }

    let opacity = f64::from(image_frame.opacity_percent.min(100)) / 100.0;
    let _ = context.save();
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    context.clip();
    context.translate(rect.x + placement.x, rect.y + placement.y);
    context.scale(
        placement.width / decoded.width.max(1) as f64,
        placement.height / decoded.height.max(1) as f64,
    );
    let _ = context.set_source_surface(&surface, 0.0, 0.0);
    let _ = context.paint_with_alpha(opacity);
    let _ = context.restore();

    context.set_source_rgba(0.45, 0.45, 0.45, 0.8);
    context.rectangle(rect.x, rect.y, rect.width, rect.height);
    let _ = context.stroke();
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

/// Draws the optional background fill for a current-date object.
fn draw_current_date_background(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    current_date: &CurrentDateObjectV1,
) {
    let Some(color) = current_date.background_color.as_deref() else {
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

/// Draws the optional current-date border.
fn draw_current_date_border(
    context: &gtk::cairo::Context,
    rect: &PointRect,
    current_date: &CurrentDateObjectV1,
) {
    let Some(border) = current_date.border.as_ref() else {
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
    let Ok(now) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    now.format("%Y-%m-%d %H:%M")
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Returns the current date text formatted from an optional saved format string.
fn current_date_text(format: &Option<String>) -> String {
    let Ok(date_time) = gtk::glib::DateTime::now_local() else {
        return String::new();
    };
    let format = format.as_deref().unwrap_or("%Y-%m-%d %H:%M");
    date_time
        .format(format)
        .map(|text| text.to_string())
        .unwrap_or_default()
}

/// Rebuilds the widget tree and inspector for the current editor selection.
fn refresh_editor_sidebars(
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    assets: &Rc<RefCell<ReportAssetsV1>>,
    attachments: &Rc<RefCell<ReportAttachmentsV1>>,
    assets_changed: &Rc<dyn Fn()>,
    attachments_changed: &Rc<dyn Fn()>,
    expanded_widget_ids: &Rc<RefCell<BTreeSet<String>>>,
    state: &Rc<RefCell<EditorViewportState>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    canvas: &gtk::DrawingArea,
    page_id: String,
    report_file_path: Option<PathBuf>,
    query_result_column_names: Vec<String>,
    query_result_column_names_by_query_name: HashMap<String, Vec<String>>,
    report_title: &str,
) {
    update_editor_canvas_extent(canvas, state, &objects.borrow());
    state.borrow_mut().selected_object_id = selection_state
        .borrow()
        .primary_widget_id()
        .map(ToString::to_string);

    let page_id_for_widgets = page_id.clone();
    let query_result_column_names_for_refresh = query_result_column_names.clone();
    let refresh_again = {
        let widget_tree_host = widget_tree_host.clone();
        let inspector_host = inspector_host.clone();
        let objects = objects.clone();
        let selection_state = selection_state.clone();
        let assets = assets.clone();
        let attachments = attachments.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let expanded_widget_ids = expanded_widget_ids.clone();
        let state = state.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let canvas = canvas.clone();
        let report_title = report_title.to_string();
        let report_file_path = report_file_path.clone();
        let query_result_column_names_for_refresh = query_result_column_names_for_refresh.clone();
        let query_result_column_names_by_query_name_for_refresh =
            query_result_column_names_by_query_name.clone();
        Rc::new(move || {
            refresh_editor_sidebars(
                &widget_tree_host,
                &inspector_host,
                &objects,
                &selection_state,
                &assets,
                &attachments,
                &assets_changed,
                &attachments_changed,
                &expanded_widget_ids,
                &state,
                &history,
                &history_changed,
                &objects_changed,
                &canvas,
                page_id.clone(),
                report_file_path.clone(),
                query_result_column_names_for_refresh.clone(),
                query_result_column_names_by_query_name_for_refresh.clone(),
                &report_title,
            );
        })
    };

    let refresh_again_for_add = refresh_again.clone();
    let refresh_again_for_move = refresh_again.clone();
    let refresh_again_for_selection = refresh_again.clone();
    let refresh_again_for_tree = refresh_again.clone();

    {
        let objects_snapshot = objects.borrow();
        widget_tree::show_widget_tree_sidebar(
            widget_tree_host,
            report_title,
            &objects_snapshot,
            &query_result_column_names,
            &query_result_column_names_by_query_name,
            selection_state.clone(),
            expanded_widget_ids.clone(),
            {
                let objects = objects.clone();
                let objects_changed = objects_changed.clone();
                let selection_state = selection_state.clone();
                let area = canvas.clone();
                let page_id = page_id_for_widgets.clone();
                let refresh_again = refresh_again_for_add.clone();
                move |kind| {
                    if add_widget_to_page(
                        &objects,
                        &selection_state,
                        &objects_changed,
                        &area,
                        &page_id,
                        kind,
                    ) {
                        refresh_again();
                    }
                }
            },
            {
                let objects = objects.clone();
                let objects_changed = objects_changed.clone();
                let selection_state = selection_state.clone();
                let area = canvas.clone();
                let refresh_again = refresh_again_for_move.clone();
                move |delta| {
                    if move_selected_widget_z_index(
                        &objects,
                        &selection_state,
                        &objects_changed,
                        &area,
                        delta,
                    ) {
                        refresh_again();
                    }
                }
            },
            {
                let refresh_again = refresh_again_for_selection.clone();
                move |_| refresh_again()
            },
            {
                let refresh_again = refresh_again_for_tree.clone();
                move || refresh_again()
            },
        );
    }

    show_selected_object_inspector(
        inspector_host,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        assets.clone(),
        attachments.clone(),
        report_file_path,
        assets_changed.clone(),
        attachments_changed.clone(),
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
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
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
            assets,
            assets_changed,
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
    let child_selection = matches!(primary_target, SelectionTargetV1::SubComponent { .. });
    match object.kind {
        PageObjectKindV1::QueryTable(query_table) if child_selection => {
            build_query_table_child_inspector(
                host,
                state,
                objects,
                selection_state,
                assets,
                attachments,
                report_file_path.clone(),
                assets_changed,
                attachments_changed,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                query_table,
                canvas,
                selected_targets,
            );
        }
        PageObjectKindV1::QueryTable(query_table) => {
            build_query_table_widget_inspector(
                host,
                state,
                objects,
                selection_state,
                assets,
                attachments,
                report_file_path.clone(),
                assets_changed,
                attachments_changed,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                query_table,
                canvas,
            );
        }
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
        PageObjectKindV1::CurrentDate(current_date) => {
            build_current_date_inspector(
                host,
                state,
                objects,
                selection_state,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                current_date,
                canvas,
            );
        }
        PageObjectKindV1::ImageFrame(image_frame) => {
            let attachments = attachments.clone();
            build_image_frame_inspector(
                host,
                state,
                objects,
                selection_state,
                assets,
                attachments,
                report_file_path.as_deref(),
                assets_changed,
                attachments_changed,
                history,
                history_changed,
                objects_changed,
                object.id,
                object_frame,
                image_frame,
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
    assets: Rc<RefCell<ReportAssetsV1>>,
    assets_changed: Rc<dyn Fn()>,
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
    let _ = (&assets, &assets_changed);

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

/// Builds the inspector controls for a current-date page object.
fn build_current_date_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    current_date: CurrentDateObjectV1,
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

    let title = gtk::Label::new(Some("Current Date"));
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

    append_current_date_format_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        current_date.format.clone(),
        canvas.clone(),
    );
    append_current_date_font_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        &current_date.style,
        canvas.clone(),
    );
    append_current_date_color_button_row(
        &root,
        "Font Color",
        &current_date.style.color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.style.color = value,
    );
    append_current_date_optional_color_button_row(
        &root,
        "Background Color",
        current_date.background_color.as_deref().unwrap_or(""),
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        |frame, value| frame.background_color = value,
    );
    append_current_date_border_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id,
        current_date.border,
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

/// Builds the inspector controls for an image page object.
fn build_image_frame_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<&Path>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    image_frame: ImageFrameObjectV1,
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

    let title = gtk::Label::new(Some("Image"));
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

    let file_row = inspector_setting_row("File");
    let file_label = gtk::Label::new(Some(&image_frame_display_name(
        &image_frame,
        &assets.borrow(),
        &attachments.borrow(),
        report_file_path,
    )));
    file_label.set_hexpand(true);
    file_label.set_xalign(0.0);
    file_label.set_ellipsize(relm4::gtk::pango::EllipsizeMode::End);
    let clear_button = gtk::Button::with_label("Clear");
    let browse_button = gtk::Button::with_label("Browse");
    {
        let objects = objects.clone();
        let file_label = file_label.clone();
        let assets = assets.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        clear_button.connect_clicked(move |_| {
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.source = ImageSourceV1::Embedded {
                        attachment_hash: String::new(),
                    };
                    frame.asset_id = None;
                },
            );
            let legacy_asset_id = image_asset_id_for_object(&object_id);
            assets.borrow_mut().images.remove(&legacy_asset_id);
            file_label.set_label("No file selected");
            assets_changed();
            attachments_changed();
            canvas.queue_draw();
        });
    }
    {
        let objects = objects.clone();
        let file_label = file_label.clone();
        let attachments = attachments.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        let report_file_path = report_file_path.map(PathBuf::from);
        let current_source = image_frame.source.clone();
        browse_button.connect_clicked(move |button| {
            let transient_parent = button
                .root()
                .and_then(|root| root.downcast::<gtk::Window>().ok());
            let dialog = if let Some(parent) = transient_parent.as_ref() {
                gtk::FileChooserDialog::builder()
                    .title("Select Image")
                    .transient_for(parent)
                    .modal(true)
                    .action(gtk::FileChooserAction::Open)
                    .build()
            } else {
                gtk::FileChooserDialog::builder()
                    .title("Select Image")
                    .modal(true)
                    .action(gtk::FileChooserAction::Open)
                    .build()
            };
            dialog.add_button("Cancel", gtk::ResponseType::Cancel);
            dialog.add_button("Open", gtk::ResponseType::Accept);
            dialog.set_default_response(gtk::ResponseType::Accept);
            let filter = gtk::FileFilter::new();
            filter.add_pattern("*.png");
            filter.add_pattern("*.jpg");
            filter.add_pattern("*.jpeg");
            filter.add_pattern("*.gif");
            filter.add_pattern("*.webp");
            filter.add_pattern("*.tif");
            filter.add_pattern("*.tiff");
            filter.add_pattern("*.svg");
            filter.set_name(Some("Images"));
            dialog.add_filter(&filter);
            let file_label = file_label.clone();
            let attachments = attachments.clone();
            let assets_changed = assets_changed.clone();
            let history = history.clone();
            let history_changed = history_changed.clone();
            let objects_changed = objects_changed.clone();
            let object_id = object_id.clone();
            let canvas = canvas.clone();
            let objects_for_response = objects.clone();
            let report_file_path = report_file_path.clone();
            let current_source = current_source.clone();
            let attachments_changed = attachments_changed.clone();
            dialog.connect_response(move |dialog, response| {
                if response != gtk::ResponseType::Accept {
                    dialog.destroy();
                    return;
                }
                let Some(file) = dialog.file() else {
                    dialog.destroy();
                    return;
                };
                let Some(path) = file.path() else {
                    dialog.destroy();
                    return;
                };
                let Ok(bytes) = std::fs::read(&path) else {
                    dialog.destroy();
                    return;
                };
                let source_hash = image_source_hash(&bytes);
                if let Some(attachment) = attachments
                    .borrow()
                    .attachments
                    .get(&source_hash)
                    .cloned()
                {
                    let label = image_attachment_display_name(&attachment);
                    update_image_frame(
                        &objects_for_response,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &object_id,
                        |frame| {
                            frame.source = ImageSourceV1::Embedded {
                                attachment_hash: source_hash.clone(),
                            };
                            frame.asset_id = None;
                        },
                    );
                    file_label.set_label(&label);
                    attachments_changed();
                    canvas.queue_draw();
                    dialog.close();
                    return;
                }

                let Some(mime_type) = guess_image_mime_type(&bytes, file_name_for_path(&path).as_deref()) else {
                    dialog.destroy();
                    return;
                };

                let apply_selection: Rc<dyn Fn(ImageSourceV1, String)> = {
                    let objects = objects_for_response.clone();
                    let history = history.clone();
                    let history_changed = history_changed.clone();
                    let objects_changed = objects_changed.clone();
                    let object_id = object_id.clone();
                    let file_label = file_label.clone();
                    let assets_changed = assets_changed.clone();
                    let attachments_changed = attachments_changed.clone();
                    let canvas = canvas.clone();
                    Rc::new(move |source, label| {
                        update_image_frame(
                            &objects,
                            &history,
                            &history_changed,
                            &objects_changed,
                            &object_id,
                            |frame| {
                                frame.source = source.clone();
                                frame.asset_id = None;
                            },
                        );
                        file_label.set_label(&label);
                        attachments_changed();
                        canvas.queue_draw();
                    })
                };

                prompt_image_source_choice_dialog(
                    transient_parent.clone(),
                    path.clone(),
                    bytes,
                    file_name_for_path(&path),
                    mime_type,
                    source_hash,
                    attachments.clone(),
                    report_file_path.clone(),
                    current_source.clone(),
                    apply_selection,
                );
                dialog.close();
            });
            dialog.present();
        });
    }
    file_row.append(&file_label);
    file_row.append(&clear_button);
    file_row.append(&browse_button);
    root.append(&file_row);

    let background_row = inspector_setting_row("Background");
    let background_button = gtk::ColorButton::new();
    if let Some(color) = image_frame.background_color.as_deref() {
        background_button.set_rgba(&rgba_from_hex(color));
    }
    let background_clear = gtk::Button::with_label("Clear");
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        background_button.connect_rgba_notify(move |button| {
            let value = hex_from_rgba(&button.rgba());
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.background_color = Some(value.clone());
                },
            );
            canvas.queue_draw();
        });
    }
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        background_clear.connect_clicked(move |_| {
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.background_color = None;
                },
            );
            canvas.queue_draw();
        });
    }
    background_row.append(&background_button);
    background_row.append(&background_clear);
    root.append(&background_row);

    root.append(&field_label("Fit"));
    let fit_mode = gtk::ComboBoxText::new();
    for (id, label) in [
        ("none", "None"),
        ("fill", "Fill"),
        ("contain", "Contain"),
        ("cover", "Cover"),
    ] {
        fit_mode.append(Some(id), label);
    }
    fit_mode.set_active_id(Some(image_fit_mode_id(image_frame.fit_mode)));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        fit_mode.connect_changed(move |combo| {
            if let Some(id) = combo.active_id() {
                let fit_mode = match id.as_str() {
                    "none" => ImageFitModeV1::None,
                    "fill" => ImageFitModeV1::Fill,
                    "cover" => ImageFitModeV1::Cover,
                    _ => ImageFitModeV1::Contain,
                };
                update_image_frame(
                    &objects,
                    &history,
                    &history_changed,
                    &objects_changed,
                    &object_id,
                    |frame| {
                        frame.fit_mode = fit_mode;
                    },
                );
                canvas.queue_draw();
            }
        });
    }
    root.append(&fit_mode);

    root.append(&field_label("Opacity"));
    let opacity = gtk::Scale::with_range(gtk::Orientation::Horizontal, 0.0, 100.0, 1.0);
    opacity.set_draw_value(true);
    opacity.set_value(f64::from(image_frame.opacity_percent.min(100)));
    {
        let objects = objects.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let object_id = object_id.clone();
        let canvas = canvas.clone();
        opacity.connect_value_changed(move |scale| {
            update_image_frame(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                |frame| {
                    frame.opacity_percent = scale.value().round().clamp(0.0, 100.0) as u8;
                },
            );
            canvas.queue_draw();
        });
    }
    root.append(&opacity);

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

/// Returns a display label for one image attachment stored in the report.
fn image_attachment_display_name(attachment: &ReportAttachmentV1) -> String {
    attachment
        .original_filename
        .as_deref()
        .or(if attachment.mime_type.trim().is_empty() {
            None
        } else {
            Some(attachment.mime_type.as_str())
        })
        .unwrap_or(attachment.source_hash.as_str())
        .to_string()
}

/// Returns a display label for one image frame using the active source model.
fn image_frame_display_name(
    image_frame: &ImageFrameObjectV1,
    assets: &ReportAssetsV1,
    attachments: &ReportAttachmentsV1,
    report_file_path: Option<&Path>,
) -> String {
    match &image_frame.source {
        ImageSourceV1::Embedded { attachment_hash } => attachments
            .attachments
            .get(attachment_hash)
            .map(image_attachment_display_name)
            .or_else(|| {
                image_frame
                    .asset_id
                    .as_deref()
                    .map(|asset_id| image_asset_display_name(assets, asset_id))
            })
            .unwrap_or_else(|| String::from("No file selected")),
        ImageSourceV1::Linked { path, path_kind } => {
            get_image_display_path(path, *path_kind, report_file_path)
        }
    }
}

/// Returns a display label for one legacy image asset stored in the report.
fn image_asset_display_name(assets: &ReportAssetsV1, asset_id: &str) -> String {
    let Some(asset) = assets.find_image(asset_id) else {
        return String::from("No file selected");
    };
    asset
        .original_filename
        .as_deref()
        .or(if asset.mime_type.trim().is_empty() {
            None
        } else {
            Some(asset.mime_type.as_str())
        })
        .unwrap_or(asset.id.as_str())
        .to_string()
}

/// Returns a relative path from a report directory to a selected file path.
fn relative_path_from(report_dir: &Path, target_path: &Path) -> PathBuf {
    let report_components = report_dir.components().collect::<Vec<_>>();
    let target_components = target_path.components().collect::<Vec<_>>();
    let mut common_prefix_len = 0usize;

    while common_prefix_len < report_components.len()
        && common_prefix_len < target_components.len()
        && report_components[common_prefix_len] == target_components[common_prefix_len]
    {
        common_prefix_len += 1;
    }

    let mut relative = PathBuf::new();
    for _ in common_prefix_len..report_components.len() {
        relative.push("..");
    }
    for component in target_components.into_iter().skip(common_prefix_len) {
        relative.push(component.as_os_str());
    }

    if relative.as_os_str().is_empty() {
        PathBuf::from(".")
    } else {
        relative
    }
}

/// Returns the path to store for a linked image selection.
fn linked_image_selection_path(
    selected_path: &Path,
    report_file_path: Option<&Path>,
    path_kind: ImageLinkPathKindV1,
) -> String {
    match path_kind {
        ImageLinkPathKindV1::Absolute => selected_path.to_string_lossy().to_string(),
        ImageLinkPathKindV1::Relative => report_file_path
            .and_then(|path| path.parent())
            .map(|report_dir| relative_path_from(report_dir, selected_path))
            .unwrap_or_else(|| selected_path.to_path_buf())
        .to_string_lossy()
        .to_string(),
    }
}

/// Identifies which image-source card is active in the wizard.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageSourceWizardChoice {
    /// Store only a file path for the image.
    Link,
    /// Copy the image bytes into the report.
    Embed,
}

/// Presents the split wizard after the user has already selected a file.
fn prompt_image_source_choice_dialog(
    transient_parent: Option<gtk::Window>,
    selected_path: PathBuf,
    bytes: Vec<u8>,
    original_filename: Option<String>,
    mime_type: String,
    source_hash: String,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    current_source: ImageSourceV1,
    apply_selection: Rc<dyn Fn(ImageSourceV1, String)>,
) {
    install_image_source_wizard_css();

    let application = relm4::main_application();
    let window = if let Some(parent) = transient_parent.as_ref() {
        gtk::Window::builder()
            .application(&application)
            .title("Image Source")
            .default_width(960)
            .default_height(468)
            .transient_for(parent)
            .modal(true)
            .build()
    } else {
        gtk::Window::builder()
            .application(&application)
            .title("Image Source")
            .default_width(960)
            .default_height(468)
            .modal(true)
            .build()
    };
    window.add_css_class("image-source-wizard-window");
    install_escape_to_close(&window);

    let decoded = match decode_image_bytes(&bytes, &mime_type, original_filename.as_deref()) {
        Ok(decoded) => decoded,
        Err(_) => {
            window.close();
            return;
        }
    };
    let selected_choice = Rc::new(Cell::new(match current_source {
        ImageSourceV1::Linked { .. } => ImageSourceWizardChoice::Link,
        ImageSourceV1::Embedded { .. } => ImageSourceWizardChoice::Embed,
    }));
    let selected_path_kind = Rc::new(Cell::new(match current_source {
        ImageSourceV1::Linked { path_kind, .. } => path_kind,
        _ => ImageLinkPathKindV1::Absolute,
    }));
    let selected_link_source_path = Rc::new(RefCell::new(selected_path.to_string_lossy().to_string()));
    let selected_resize_preset = Rc::new(RefCell::new(
        get_default_resize_preset(bytes.len(), decoded.width, decoded.height)
            .unwrap_or("Use original size")
            .to_string(),
    ));
    let parent_dir_available = report_file_path.as_ref().and_then(|path| path.parent()).is_some();
    if !parent_dir_available && matches!(selected_path_kind.get(), ImageLinkPathKindV1::Relative) {
        selected_path_kind.set(ImageLinkPathKindV1::Absolute);
    }
    let selected_custom_dimensions = Rc::new(Cell::new({
        let preset = selected_resize_preset.borrow().clone();
        resize_target_dimensions(
            &preset,
            decoded.width,
            decoded.height,
            (decoded.width, decoded.height),
        )
    }));

    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let stack = gtk::Stack::new();
    stack.set_hexpand(true);
    stack.set_vexpand(true);
    stack.set_transition_type(gtk::StackTransitionType::SlideLeftRight);
    stack.set_transition_duration(180);
    root.append(&stack);
    window.set_child(Some(&root));

    let apply_link_selection: Rc<dyn Fn()> = {
        let selected_path = selected_path.clone();
        let report_file_path = report_file_path.clone();
        let selected_path_kind = selected_path_kind.clone();
        let apply_selection = apply_selection.clone();
        Rc::new(move || {
            let path_kind = selected_path_kind.get();
            let path_string = linked_image_selection_path(
                &selected_path,
                report_file_path.as_deref(),
                path_kind,
            );
            let label = get_image_display_path(&path_string, path_kind, report_file_path.as_deref());
            apply_selection(
                ImageSourceV1::Linked {
                    path: path_string,
                    path_kind,
                },
                label,
            );
        })
    };

    let finalize_embedded_selection: Rc<dyn Fn()> = {
        let attachments = attachments.clone();
        let apply_selection = apply_selection.clone();
        let selected_resize_preset = selected_resize_preset.clone();
        let selected_custom_dimensions = selected_custom_dimensions.clone();
        let source_hash = source_hash.clone();
        let mime_type = mime_type.clone();
        let original_filename = original_filename.clone();
        let bytes = bytes.clone();
        let decoded = decoded.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            let (attachment_bytes, attachment_mime_type, width, height) = if preset
                == "Use original size"
            {
                let (width, height) = get_image_dimensions(&bytes)
                    .ok()
                    .map(|(width, height)| (Some(width), Some(height)))
                    .unwrap_or((None, None));
                (
                    bytes.clone(),
                    mime_type.clone(),
                    width.unwrap_or(decoded.width),
                    height.unwrap_or(decoded.height),
                )
            } else {
                let (target_width, target_height) = resize_target_dimensions(
                    &preset,
                    decoded.width,
                    decoded.height,
                    selected_custom_dimensions.get(),
                );
                let Ok(resized_bytes) =
                    resize_decoded_image_to_png_bytes(&decoded, target_width, target_height)
                else {
                    return;
                };
                (
                    resized_bytes,
                    String::from("image/png"),
                    target_width,
                    target_height,
                )
            };

            let attachment = {
                let mut attachments = attachments.borrow_mut();
                if let Some(existing) = attachments.attachments.get(&source_hash) {
                    existing.clone()
                } else {
                    let attachment = ReportAttachmentV1 {
                        source_hash: source_hash.clone(),
                        kind: ReportAttachmentKindV1::Image,
                        mime_type: attachment_mime_type,
                        width: Some(width),
                        height: Some(height),
                        data_base64: gtk::glib::base64_encode(&attachment_bytes).to_string(),
                        original_filename: original_filename.clone(),
                    };
                    attachments
                        .attachments
                        .insert(source_hash.clone(), attachment.clone());
                    attachment
                }
            };
            let label = image_attachment_display_name(&attachment);
            apply_selection(
                ImageSourceV1::Embedded {
                    attachment_hash: source_hash.clone(),
                },
                label,
            );
        })
    };

    let step_stack = stack.clone();
    let source_page = build_image_source_choice_page(
        &selected_choice,
        &selected_path_kind,
        &selected_link_source_path,
        report_file_path.as_deref(),
        &step_stack,
        apply_link_selection.clone(),
    );
    let resize_page = build_image_resize_page(
        &decoded,
        bytes.len(),
        selected_path
            .file_name()
            .map(|name| name.to_string_lossy().to_string())
            .or_else(|| original_filename.clone()),
        &selected_resize_preset,
        &selected_custom_dimensions,
        &step_stack,
        finalize_embedded_selection.clone(),
    );
    stack.add_named(&source_page, Some("source"));
    stack.add_named(&resize_page, Some("resize"));
    stack.set_visible_child_name("source");

    window.present();
}

/// Builds the source-selection page of the image source wizard.
fn build_image_source_choice_page(
    selected_choice: &Rc<Cell<ImageSourceWizardChoice>>,
    selected_path_kind: &Rc<Cell<ImageLinkPathKindV1>>,
    selected_link_source_path: &Rc<RefCell<String>>,
    report_file_path: Option<&Path>,
    stack: &gtk::Stack,
    apply_link_selection: Rc<dyn Fn()>,
) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.add_css_class("image-source-wizard-page");

    let title = gtk::Label::new(Some("Choose how the image should be stored"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    page.append(&title);

    let description = gtk::Label::new(Some(
        "Link if the report will stay on the same machine. Embed if the report will be shared, moved, or archived.",
    ));
    description.set_wrap(true);
    description.set_xalign(0.0);
    description.add_css_class("dim-label");
    page.append(&description);

    let options_grid = gtk::Grid::new();
    options_grid.set_hexpand(true);
    options_grid.set_vexpand(true);
    options_grid.set_column_homogeneous(true);
    options_grid.set_row_homogeneous(true);

    let link_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    link_card.set_hexpand(true);
    link_card.set_vexpand(true);
    link_card.set_margin_top(6);
    link_card.set_margin_bottom(6);
    link_card.set_margin_start(6);
    link_card.set_margin_end(6);
    link_card.add_css_class("image-source-card");
    let link_title = gtk::Label::new(Some("Link"));
    link_title.add_css_class("image-source-option-title");
    link_title.set_xalign(0.0);
    let link_description = gtk::Label::new(Some(
        "Store a path to the image on disk. Use this when the report will stay on the same machine or when you want the image to update automatically if the file changes.",
    ));
    link_description.add_css_class("image-source-option-description");
    link_description.set_wrap(true);
    link_description.set_xalign(0.0);
    link_card.append(&link_title);
    link_card.append(&link_description);

    let path_kind_box = gtk::Box::new(gtk::Orientation::Vertical, 8);
    path_kind_box.set_margin_top(4);
    path_kind_box.set_margin_start(8);
    let absolute_button = gtk::CheckButton::with_label("Absolute Path");
    let relative_button = gtk::CheckButton::with_label("Relative Path");
    relative_button.set_group(Some(&absolute_button));
    let parent_dir_available = report_file_path.and_then(|path| path.parent()).is_some();
    relative_button.set_sensitive(parent_dir_available);
    if !parent_dir_available {
        relative_button.set_tooltip_text(Some(
            "Relative linked images are only available after the report has been saved.",
        ));
    }
    let warning_label = gtk::Label::new(Some(
        "Warning: Relative paths can only be used once this report has been saved",
    ));
    warning_label.add_css_class("warning");
    warning_label.set_wrap(true);
    warning_label.set_xalign(0.0);
    warning_label.set_visible(!parent_dir_available);
    absolute_button.set_active(matches!(
        selected_path_kind.get(),
        ImageLinkPathKindV1::Absolute
    ));
    relative_button.set_active(matches!(
        selected_path_kind.get(),
        ImageLinkPathKindV1::Relative
    ));
    path_kind_box.append(&absolute_button);
    path_kind_box.append(&relative_button);
    link_card.append(&path_kind_box);
    link_card.append(&warning_label);

    let link_path_preview = gtk::Label::new(None);
    link_path_preview.add_css_class("dim-label");
    link_path_preview.set_wrap(true);
    link_path_preview.set_wrap_mode(gtk::pango::WrapMode::WordChar);
    link_path_preview.set_xalign(0.0);
    link_card.append(&link_path_preview);

    let embed_card = gtk::Box::new(gtk::Orientation::Vertical, 12);
    embed_card.set_hexpand(true);
    embed_card.set_vexpand(true);
    embed_card.set_margin_top(6);
    embed_card.set_margin_bottom(6);
    embed_card.set_margin_start(6);
    embed_card.set_margin_end(6);
    embed_card.add_css_class("image-source-card");
    let embed_title = gtk::Label::new(Some("Embed"));
    embed_title.add_css_class("image-source-option-title");
    embed_title.set_xalign(0.0);
    let embed_description = gtk::Label::new(Some(
        "Copy the image into the report file. Use this when the report will be shared, moved, or archived and needs to stay self-contained.",
    ));
    embed_description.add_css_class("image-source-option-description");
    embed_description.set_wrap(true);
    embed_description.set_xalign(0.0);
    embed_card.append(&embed_title);
    embed_card.append(&embed_description);
    let embed_spacer = gtk::Box::new(gtk::Orientation::Vertical, 0);
    embed_spacer.set_vexpand(true);
    embed_card.append(&embed_spacer);

    let link_card_for_click = link_card.clone();
    let embed_card_for_click = embed_card.clone();
    let primary_button = gtk::Button::with_label("Add Image");
    primary_button.add_css_class("suggested-action");
    let link_path_preview_for_update = link_path_preview.clone();
    let selected_link_source_path_for_update = selected_link_source_path.clone();
    let report_file_path_for_preview = report_file_path.map(PathBuf::from);
    let update_link_preview: Rc<dyn Fn()> = {
        let selected_path_kind = selected_path_kind.clone();
        Rc::new(move || {
            let preview_text = selected_link_source_path_for_update.borrow().clone();
            if preview_text.is_empty() {
                link_path_preview_for_update
                    .set_label("The image will be linked as: (no file path selected)");
                return;
            }
            let display = get_image_display_path(
                &preview_text,
                selected_path_kind.get(),
                report_file_path_for_preview.as_deref(),
            );
            link_path_preview_for_update
                .set_label(&format!("The image will be linked as: {display}"));
        })
    };
    let apply_choice_ui: Rc<dyn Fn(ImageSourceWizardChoice)> = {
        let selected_choice = selected_choice.clone();
        let absolute_button = absolute_button.clone();
        let relative_button = relative_button.clone();
        let primary_button = primary_button.clone();
        let stack = stack.clone();
        let update_link_preview = update_link_preview.clone();
        Rc::new(move |choice| {
            selected_choice.set(choice);
            link_card_for_click.remove_css_class("image-source-card-selected");
            embed_card_for_click.remove_css_class("image-source-card-selected");
            let footer_label = match choice {
                ImageSourceWizardChoice::Link => "Add Image",
                ImageSourceWizardChoice::Embed => "Next",
            };
            primary_button.set_label(footer_label);
            if matches!(choice, ImageSourceWizardChoice::Link) {
                link_card_for_click.add_css_class("image-source-card-selected");
                absolute_button.set_sensitive(true);
                relative_button.set_sensitive(parent_dir_available);
                warning_label.set_visible(!parent_dir_available);
                update_link_preview();
            } else {
                embed_card_for_click.add_css_class("image-source-card-selected");
                absolute_button.set_sensitive(false);
                relative_button.set_sensitive(false);
                warning_label.set_visible(false);
                link_path_preview.set_label("The image will be linked as: ");
            }
            stack.queue_draw();
        })
    };

    {
        let apply_choice_ui = apply_choice_ui.clone();
        let selected_path_kind = selected_path_kind.clone();
        let update_link_preview = update_link_preview.clone();
        absolute_button.connect_toggled(move |button| {
            if button.is_active() {
                selected_path_kind.set(ImageLinkPathKindV1::Absolute);
                update_link_preview();
                apply_choice_ui(ImageSourceWizardChoice::Link);
            }
        });
    }
    {
        let apply_choice_ui = apply_choice_ui.clone();
        let selected_path_kind = selected_path_kind.clone();
        let update_link_preview = update_link_preview.clone();
        relative_button.connect_toggled(move |button| {
            if button.is_active() {
                selected_path_kind.set(ImageLinkPathKindV1::Relative);
                update_link_preview();
                apply_choice_ui(ImageSourceWizardChoice::Link);
            }
        });
    }

    {
        let apply_choice_ui = apply_choice_ui.clone();
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |_, _, _, _| {
            apply_choice_ui(ImageSourceWizardChoice::Link);
        });
        link_card.add_controller(gesture);
    }
    {
        let apply_choice_ui = apply_choice_ui.clone();
        let gesture = gtk::GestureClick::new();
        gesture.connect_released(move |_, _, _, _| {
            apply_choice_ui(ImageSourceWizardChoice::Embed);
        });
        embed_card.add_controller(gesture);
    }

    options_grid.attach(&link_card, 0, 0, 1, 1);
    options_grid.attach(&embed_card, 1, 0, 1, 1);

    let options = gtk::Overlay::new();
    options.set_hexpand(true);
    options.set_vexpand(true);
    options.set_child(Some(&options_grid));

    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_halign(gtk::Align::Center);
    divider.set_valign(gtk::Align::Fill);
    divider.set_margin_top(8);
    divider.set_margin_bottom(8);
    options.add_overlay(&divider);

    page.append(&options);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_margin_top(4);
    let footer_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    let cancel_button = gtk::Button::with_label("Cancel");
    footer.append(&footer_spacer);
    footer.append(&cancel_button);
    footer.append(&primary_button);
    page.append(&footer);

    {
        let stack = stack.clone();
        cancel_button.connect_clicked(move |_| {
            if let Some(root) = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok()) {
                root.close();
            }
        });
    }

    {
        let stack = stack.clone();
        let selected_choice = selected_choice.clone();
        let apply_link_selection = apply_link_selection.clone();
        primary_button.connect_clicked(move |_| match selected_choice.get() {
            ImageSourceWizardChoice::Link => {
                apply_link_selection();
                if let Some(root) = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok()) {
                    root.close();
                }
            }
            ImageSourceWizardChoice::Embed => {
                stack.set_visible_child_name("resize");
            }
        });
    }

    let initial_choice = selected_choice.get();
    apply_choice_ui(initial_choice);
    update_link_preview();

    page
}

/// Builds the resize-and-preview page of the image source wizard.
fn build_image_resize_page(
    decoded: &crate::image_support::DecodedImageV1,
    file_size: usize,
    source_file_name: Option<String>,
    selected_resize_preset: &Rc<RefCell<String>>,
    selected_custom_dimensions: &Rc<Cell<(u32, u32)>>,
    stack: &gtk::Stack,
    finalize_embedded_selection: Rc<dyn Fn()>,
) -> gtk::Box {
    let page = gtk::Box::new(gtk::Orientation::Vertical, 14);
    page.set_margin_top(18);
    page.set_margin_bottom(18);
    page.set_margin_start(18);
    page.set_margin_end(18);
    page.set_hexpand(true);
    page.set_vexpand(true);
    page.add_css_class("image-source-wizard-page");

    let title = gtk::Label::new(Some("Resize embedded copy"));
    title.add_css_class("heading");
    title.set_xalign(0.0);
    page.append(&title);

    let description = gtk::Label::new(Some(
        "Preview the selected image on the left and choose the embedded size on the right.",
    ));
    description.set_wrap(true);
    description.set_xalign(0.0);
    description.add_css_class("dim-label");
    page.append(&description);

    let content = gtk::Grid::new();
    content.set_hexpand(true);
    content.set_vexpand(true);
    content.set_column_homogeneous(true);
    content.set_row_homogeneous(true);

    let preview_surface = decoded_image_to_cairo_surface(decoded).ok();
    let preview_panel = gtk::Overlay::new();
    preview_panel.set_hexpand(true);
    preview_panel.set_vexpand(true);
    preview_panel.add_css_class("image-source-preview-pane");

    let preview_frame = gtk::Frame::new(None);
    preview_frame.set_hexpand(true);
    preview_frame.set_vexpand(true);
    preview_frame.add_css_class("image-source-preview-frame");

    let preview_area = gtk::DrawingArea::new();
    preview_area.set_hexpand(true);
    preview_area.set_vexpand(true);
    preview_area.set_content_width(360);
    preview_area.set_content_height(360);
    if let Some(surface) = preview_surface {
        let surface_width = decoded.width as f64;
        let surface_height = decoded.height as f64;
        preview_area.set_draw_func(move |_, context, width, height| {
            draw_resize_preview(
                context,
                width,
                height,
                &surface,
                surface_width,
                surface_height,
            );
        });
    }
    preview_frame.set_child(Some(&preview_area));
    preview_panel.set_child(Some(&preview_frame));

    let preview_info_card = gtk::Box::new(gtk::Orientation::Vertical, 4);
    preview_info_card.add_css_class("image-source-preview-info-card");
    preview_info_card.set_halign(gtk::Align::Center);
    preview_info_card.set_valign(gtk::Align::End);
    preview_info_card.set_margin_bottom(14);
    preview_info_card.set_margin_start(14);
    preview_info_card.set_margin_end(14);
    let preview_info_label = gtk::Label::new(Some(&format!(
        "File name: {}\nFile size: {}\nImage dimensions: {}x{}",
        source_file_name
            .as_deref()
            .filter(|name| !name.trim().is_empty())
            .unwrap_or("(unnamed image)"),
        format_decimal_bytes(file_size),
        decoded.width,
        decoded.height
    )));
    preview_info_label.set_wrap(true);
    preview_info_label.set_xalign(0.0);
    preview_info_card.append(&preview_info_label);
    preview_panel.add_overlay(&preview_info_card);

    content.attach(&preview_panel, 0, 0, 1, 1);

    let control_panel = gtk::Box::new(gtk::Orientation::Vertical, 12);
    control_panel.set_hexpand(true);
    control_panel.set_vexpand(true);
    control_panel.set_margin_start(12);
    control_panel.add_css_class("image-source-resize-pane");

    let controls_title = gtk::Label::new(Some("Resize controls"));
    controls_title.add_css_class("heading");
    controls_title.set_xalign(0.0);
    control_panel.append(&controls_title);

    let preset_label = gtk::Label::new(Some("Size preset"));
    preset_label.set_xalign(0.0);
    control_panel.append(&preset_label);

    let preset_combo = gtk::ComboBoxText::new();
    let mut preset_ids = vec![String::from("Use original size")];
    for preset in get_available_standard_sizes(decoded.width, decoded.height) {
        preset_ids.push(preset.to_string());
    }
    preset_ids.push(String::from("Custom"));
    for preset in &preset_ids {
        preset_combo.append(Some(preset), preset);
    }
    let default_preset = selected_resize_preset.borrow().clone();
    preset_combo.set_active_id(Some(&default_preset));
    control_panel.append(&preset_combo);

    let summary_label = gtk::Label::new(None);
    summary_label.add_css_class("dim-label");
    summary_label.set_xalign(0.0);
    summary_label.set_wrap(true);
    control_panel.append(&summary_label);

    let custom_dimensions = selected_custom_dimensions.clone();
    let aspect_ratio_locked = Rc::new(Cell::new(true));
    let suppress_resize_updates = Rc::new(Cell::new(false));
    let decoded_width = decoded.width;
    let decoded_height = decoded.height;

    let dimensions_row = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    let width_label = gtk::Label::new(Some("Width:"));
    width_label.set_xalign(0.0);
    let width_spin = gtk::SpinButton::with_range(1.0, 100_000.0, 1.0);
    width_spin.set_range(1.0, decoded_width as f64);
    width_spin.set_digits(0);
    width_spin.set_numeric(true);
    width_spin.set_hexpand(true);
    let aspect_lock_button = gtk::ToggleButton::new();
    aspect_lock_button.add_css_class("flat");
    aspect_lock_button.set_tooltip_text(Some("Lock aspect ratio"));
    let height_label = gtk::Label::new(Some("Height:"));
    height_label.set_xalign(0.0);
    let height_spin = gtk::SpinButton::with_range(1.0, 100_000.0, 1.0);
    height_spin.set_range(1.0, decoded_height as f64);
    height_spin.set_digits(0);
    height_spin.set_numeric(true);
    height_spin.set_hexpand(true);
    dimensions_row.append(&width_label);
    dimensions_row.append(&width_spin);
    dimensions_row.append(&aspect_lock_button);
    dimensions_row.append(&height_label);
    dimensions_row.append(&height_spin);
    control_panel.append(&dimensions_row);

    let size_change_label = gtk::Label::new(None);
    size_change_label.set_xalign(0.0);
    size_change_label.set_wrap(true);
    size_change_label.add_css_class("image-source-size-note");
    size_change_label.set_margin_top(8);
    control_panel.append(&size_change_label);

    let update_size_text: Rc<dyn Fn()> = {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let summary_label = summary_label.clone();
        let size_change_label = size_change_label.clone();
        let decoded_for_size = decoded.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            let (target_width, target_height) = resize_target_dimensions(
                &preset,
                decoded_for_size.width,
                decoded_for_size.height,
                custom_dimensions.get(),
            );
            summary_label.set_label(&resize_preset_summary_text(&preset));
            let estimated_bytes =
                estimate_embedded_png_bytes_from_dimensions(target_width, target_height);
            size_change_label.set_label(&format!(
                "Embedded images are stored as PNG images. Embedding this image will increase the file size by approximately {}.",
                format_decimal_bytes(estimated_bytes)
            ));
        })
    };

    let sync_resize_controls: Rc<dyn Fn()> = {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let width_spin = width_spin.clone();
        let height_spin = height_spin.clone();
        let aspect_lock_button = aspect_lock_button.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let update_size_text = update_size_text.clone();
        Rc::new(move || {
            let preset = selected_resize_preset.borrow().clone();
            let is_custom = preset == "Custom";
            let current_dimensions = if is_custom {
                clamp_dimensions_to_source(
                    custom_dimensions.get().0,
                    custom_dimensions.get().1,
                    decoded_width,
                    decoded_height,
                )
            } else {
                resize_target_dimensions(
                    &preset,
                    decoded_width,
                    decoded_height,
                    custom_dimensions.get(),
                )
            };

            suppress_resize_updates.set(true);
            width_spin.set_value(current_dimensions.0 as f64);
            height_spin.set_value(current_dimensions.1 as f64);
            width_spin.set_sensitive(is_custom);
            height_spin.set_sensitive(is_custom);
            aspect_lock_button.set_sensitive(is_custom);
            aspect_lock_button.set_active(aspect_ratio_locked.get());
            set_aspect_lock_button_icon(&aspect_lock_button, aspect_ratio_locked.get());
            suppress_resize_updates.set(false);
            update_size_text();
        })
    };

    {
        let selected_resize_preset = selected_resize_preset.clone();
        let sync_resize_controls = sync_resize_controls.clone();
        preset_combo.connect_changed(move |combo| {
            if let Some(id) = combo.active_id() {
                *selected_resize_preset.borrow_mut() = id.to_string();
                sync_resize_controls();
            }
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let height_spin = height_spin.clone();
        let update_size_text = update_size_text.clone();
        width_spin.connect_value_changed(move |spin| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom" {
                return;
            }
            let width = spin.value().round().max(1.0) as u32;
            let mut height = height_spin.value().round().max(1.0) as u32;
            if aspect_ratio_locked.get() {
                height = resize_height_from_width(width, decoded_width, decoded_height);
                suppress_resize_updates.set(true);
                height_spin.set_value(height as f64);
                suppress_resize_updates.set(false);
            }
            let clamped = clamp_dimensions_to_source(width, height, decoded_width, decoded_height);
            if clamped != (width, height) {
                suppress_resize_updates.set(true);
                spin.set_value(clamped.0 as f64);
                height_spin.set_value(clamped.1 as f64);
                suppress_resize_updates.set(false);
            }
            custom_dimensions.set(clamped);
            update_size_text();
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let custom_dimensions = custom_dimensions.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let width_spin = width_spin.clone();
        let update_size_text = update_size_text.clone();
        height_spin.connect_value_changed(move |spin| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom" {
                return;
            }
            let height = spin.value().round().max(1.0) as u32;
            let mut width = width_spin.value().round().max(1.0) as u32;
            if aspect_ratio_locked.get() {
                width = resize_width_from_height(height, decoded_width, decoded_height);
                suppress_resize_updates.set(true);
                width_spin.set_value(width as f64);
                suppress_resize_updates.set(false);
            }
            let clamped = clamp_dimensions_to_source(width, height, decoded_width, decoded_height);
            if clamped != (width, height) {
                suppress_resize_updates.set(true);
                width_spin.set_value(clamped.0 as f64);
                spin.set_value(clamped.1 as f64);
                suppress_resize_updates.set(false);
            }
            custom_dimensions.set(clamped);
            update_size_text();
        });
    }
    {
        let selected_resize_preset = selected_resize_preset.clone();
        let aspect_ratio_locked = aspect_ratio_locked.clone();
        let suppress_resize_updates = suppress_resize_updates.clone();
        let update_size_text = update_size_text.clone();
        aspect_lock_button.connect_toggled(move |button| {
            if suppress_resize_updates.get() || selected_resize_preset.borrow().as_str() != "Custom" {
                return;
            }
            aspect_ratio_locked.set(button.is_active());
            set_aspect_lock_button_icon(button, button.is_active());
            update_size_text();
        });
    }
    sync_resize_controls();

    let content_overlay = gtk::Overlay::new();
    content_overlay.set_hexpand(true);
    content_overlay.set_vexpand(true);
    content_overlay.set_child(Some(&content));
    let divider = gtk::Separator::new(gtk::Orientation::Vertical);
    divider.set_halign(gtk::Align::Center);
    divider.set_valign(gtk::Align::Fill);
    divider.set_margin_top(8);
    divider.set_margin_bottom(8);
    content_overlay.add_overlay(&divider);
    content.attach(&preview_panel, 0, 0, 1, 1);
    content.attach(&control_panel, 1, 0, 1, 1);
    page.append(&content_overlay);

    let footer = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    footer.set_margin_top(4);
    let back_button = gtk::Button::with_label("Back");
    let footer_spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    footer_spacer.set_hexpand(true);
    let cancel_button = gtk::Button::with_label("Cancel");
    let add_button = gtk::Button::with_label("Add Image");
    add_button.add_css_class("suggested-action");
    footer.append(&back_button);
    footer.append(&footer_spacer);
    footer.append(&cancel_button);
    footer.append(&add_button);
    page.append(&footer);

    {
        let stack = stack.clone();
        back_button.connect_clicked(move |_| {
            stack.set_visible_child_name("source");
        });
    }
    {
        let stack = stack.clone();
        cancel_button.connect_clicked(move |_| {
            if let Some(root) = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok()) {
                root.close();
            }
        });
    }
    {
        let stack = stack.clone();
        add_button.connect_clicked(move |_| {
            finalize_embedded_selection();
            if let Some(root) = stack.root().and_then(|root| root.downcast::<gtk::Window>().ok()) {
                root.close();
            }
        });
    }

    page
}

/// Draws the preview image inside the embed resize wizard.
fn draw_resize_preview(
    context: &gtk::cairo::Context,
    width: i32,
    height: i32,
    surface: &gtk::cairo::ImageSurface,
    surface_width: f64,
    surface_height: f64,
) {
    context.set_source_rgb(0.97, 0.97, 0.98);
    let _ = context.paint();

    if width <= 0 || height <= 0 || surface_width <= 0.0 || surface_height <= 0.0 {
        return;
    }

    let scale = (f64::from(width) / surface_width)
        .min(f64::from(height) / surface_height)
        .min(1.0)
        .max(0.0);
    let draw_width = surface_width * scale;
    let draw_height = surface_height * scale;
    let x = (f64::from(width) - draw_width) / 2.0;
    let y = (f64::from(height) - draw_height) / 2.0;
    let _ = context.save();
    context.translate(x, y);
    context.scale(scale, scale);
    let _ = context.set_source_surface(surface, 0.0, 0.0);
    let _ = context.paint();
    let _ = context.restore();
}

/// Returns a human-readable file-size string for the image preview metadata.
fn format_bytes(size: usize) -> String {
    let size = size as f64;
    if size >= 1024.0 * 1024.0 {
        format!("{:.1} MiB", size / (1024.0 * 1024.0))
    } else if size >= 1024.0 {
        format!("{:.1} KiB", size / 1024.0)
    } else {
        format!("{} bytes", size as usize)
    }
}

/// Returns a human-readable decimal byte size using KB, MB, and GB units.
fn format_decimal_bytes(size: usize) -> String {
    let size = size as f64;
    if size >= 1_000_000_000.0 {
        format!("{:.1} GB", size / 1_000_000_000.0)
    } else if size >= 1_000_000.0 {
        format!("{:.1} MB", size / 1_000_000.0)
    } else if size >= 1_000.0 {
        format!("{:.1} KB", size / 1_000.0)
    } else {
        format!("{} bytes", size as usize)
    }
}

/// Returns the explanatory text shown under the resize preset selector.
fn resize_preset_summary_text(preset: &str) -> String {
    match preset {
        "Use original size" => {
            String::from("The original image dimensions will be retained.")
        }
        "Small" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 1/4 the width of the page.",
        ),
        "Medium" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 1/2 the width of the page.",
        ),
        "Large" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately 3/4 the width of the page.",
        ),
        "X-Large" => String::from(
            "The aspect ratio will be retained and the image will be scaled down. Use this option if the image will occupy approximately the full page width.",
        ),
        "Custom" => String::from("The image will be resized using custom dimensions."),
        _ => String::from("The image will be resized using the selected preset."),
    }
}

/// Returns the effective dimensions for the active resize preset.
fn resize_target_dimensions(
    preset: &str,
    original_width: u32,
    original_height: u32,
    custom_dimensions: (u32, u32),
) -> (u32, u32) {
    match preset {
        "Custom" => custom_dimensions,
        "Use original size" => (original_width, original_height),
        _ => get_preset_dimensions(preset, original_width, original_height)
            .unwrap_or((original_width, original_height)),
    }
}

/// Clamps a custom image size so it never exceeds the source image dimensions.
fn clamp_dimensions_to_source(
    width: u32,
    height: u32,
    source_width: u32,
    source_height: u32,
) -> (u32, u32) {
    (
        width.min(source_width.max(1)),
        height.min(source_height.max(1)),
    )
}

/// Updates the icon shown on the aspect-ratio lock toggle.
fn set_aspect_lock_button_icon(button: &gtk::ToggleButton, locked: bool) {
    if locked {
        button.set_icon_name("changes-prevent-symbolic");
        button.set_tooltip_text(Some("Unlock aspect ratio"));
    } else {
        button.set_icon_name("changes-allow-symbolic");
        button.set_tooltip_text(Some("Lock aspect ratio"));
    }
}

/// Returns the locked height for a custom width change using the original ratio.
fn resize_height_from_width(width: u32, original_width: u32, original_height: u32) -> u32 {
    if original_width == 0 {
        return width.max(1);
    }
    ((width as f64) * (original_height as f64) / (original_width as f64))
        .round()
        .max(1.0) as u32
}

/// Returns the locked width for a custom height change using the original ratio.
fn resize_width_from_height(height: u32, original_width: u32, original_height: u32) -> u32 {
    if original_height == 0 {
        return height.max(1);
    }
    ((height as f64) * (original_width as f64) / (original_height as f64))
        .round()
        .max(1.0) as u32
}

/// Estimates the size of a 32-bit PNG using only its dimensions.
fn estimate_embedded_png_bytes_from_dimensions(width: u32, height: u32) -> usize {
    let pixel_count = u128::from(width.max(1)) * u128::from(height.max(1));
    let rgba_bytes = pixel_count.saturating_mul(4);

    /*
     * PNG compression varies a lot by content, so this is intentionally a
     * cheap heuristic rather than an attempt at exact encoding.
     */
    let estimated = ((rgba_bytes as f64) * 0.16).round() as usize + 1_024;
    estimated.max(8 * 1024)
}

/// Encodes one decoded image into resized PNG bytes.
fn resize_decoded_image_to_png_bytes(
    decoded: &crate::image_support::DecodedImageV1,
    target_width: u32,
    target_height: u32,
) -> Result<Vec<u8>, String> {
    let rgba = RgbaImage::from_raw(decoded.width, decoded.height, decoded.rgba.clone())
        .ok_or_else(|| String::from("Failed to create RGBA image for resizing."))?;
    let dynamic_image = DynamicImage::ImageRgba8(rgba);
    let resized = dynamic_image.resize_exact(target_width, target_height, FilterType::Lanczos3);
    let mut cursor = Cursor::new(Vec::new());
    resized
        .write_to(&mut cursor, ImageFormat::Png)
        .map_err(|error| format!("Unable to encode resized image as PNG: {error}"))?;
    Ok(cursor.into_inner())
}

/// Installs CSS for the image source wizard cards and panes.
fn install_image_source_wizard_css() {
    static INSTALLED: OnceLock<()> = OnceLock::new();
    INSTALLED.get_or_init(|| {
        let Some(display) = gtk::gdk::Display::default() else {
            return;
        };
        let provider = gtk::CssProvider::new();
        provider.load_from_data(
            "
            window.image-source-wizard-window {
                background-image: none;
            }

            box.image-source-wizard-page {
                background-image: none;
            }

            box.image-source-card {
                min-height: 240px;
                padding: 20px 22px;
                border-radius: 18px;
                border: 1px solid alpha(@theme_fg_color, 0.16);
                background-image: none;
                background-color: @theme_bg_color;
                box-shadow: 0 1px 2px alpha(black, 0.04);
            }

            box.image-source-card:hover {
                background-color: alpha(@accent_color, 0.05);
            }

            box.image-source-card.image-source-card-selected {
                border-color: alpha(@accent_color, 0.58);
                background-color: alpha(@accent_color, 0.11);
                box-shadow: inset 0 0 0 1px alpha(@accent_color, 0.15);
            }

            box.image-source-preview-info-card {
                padding: 10px 14px;
                border-radius: 14px;
                border: 1px solid alpha(@theme_fg_color, 0.14);
                background-color: alpha(@theme_bg_color, 0.80);
                box-shadow: 0 1px 2px alpha(black, 0.12);
            }

            label.image-source-option-title {
                font-size: 18px;
                font-weight: 700;
            }

            label.image-source-option-description {
                color: alpha(@theme_fg_color, 0.86);
            }

            label.image-source-size-note {
                color: alpha(@theme_fg_color, 0.80);
                font-style: italic;
            }

            frame.image-source-preview-frame {
                border-radius: 14px;
                border: 1px solid alpha(@theme_fg_color, 0.16);
                background-color: alpha(@theme_fg_color, 0.04);
            }

            box.image-source-preview-pane,
            box.image-source-resize-pane {
                padding: 0;
            }
            ",
        );
        gtk::style_context_add_provider_for_display(
            &display,
            &provider,
            gtk::STYLE_PROVIDER_PRIORITY_APPLICATION,
        );
    });
}

/// Installs Escape-to-close behavior on one modal window.
fn install_escape_to_close(window: &gtk::Window) {
    let key_controller = gtk::EventControllerKey::new();
    let window_for_escape = window.clone();
    key_controller.connect_key_pressed(move |_, key, _, _| {
        if key == gtk::gdk::Key::Escape {
            window_for_escape.close();
            return gtk::glib::Propagation::Stop;
        }
        gtk::glib::Propagation::Proceed
    });
    window.add_controller(key_controller);
}

/// Returns the stable asset ID used for one image widget.
fn image_asset_id_for_object(object_id: &str) -> String {
    format!("{object_id}-asset")
}

/// Returns the combo-box identifier for one saved image fit mode.
fn image_fit_mode_id(fit_mode: ImageFitModeV1) -> &'static str {
    match fit_mode {
        ImageFitModeV1::None => "none",
        ImageFitModeV1::Fill => "fill",
        ImageFitModeV1::Contain => "contain",
        ImageFitModeV1::Cover => "cover",
    }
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

/// Appends date format controls for current-date objects.
fn append_current_date_format_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    format: Option<String>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Date Format"));
    let entry = gtk::Entry::new();
    entry.set_text(format.as_deref().unwrap_or("%Y-%m-%d %H:%M"));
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
        update_current_date_object(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            |frame| {
                frame.format = Some(format.clone());
            },
        );
        canvas.queue_draw();
    });
    root.append(&entry);
    root.append(&error);
}

/// Appends font controls for current-date objects.
fn append_current_date_font_controls(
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
                update_current_date_object(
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
            update_current_date_object(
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
    connect_current_date_style_toggle(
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
    connect_current_date_style_toggle(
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
    connect_current_date_style_toggle(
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
    let align_row = build_current_date_alignment_controls(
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

/// Appends a required color swatch row for current-date objects.
fn append_current_date_color_button_row<F>(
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
    F: Fn(&mut CurrentDateObjectV1, String) + 'static,
{
    let row = inspector_setting_row(label);
    let button = gtk::ColorButton::new();
    button.set_rgba(&rgba_from_hex(value));
    button.connect_rgba_notify(move |button| {
        let value = hex_from_rgba(&button.rgba());
        update_current_date_object(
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

/// Appends an optional color swatch row for current-date objects.
fn append_current_date_optional_color_button_row<F>(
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
    F: Fn(&mut CurrentDateObjectV1, Option<String>) + 'static,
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
        update_current_date_object(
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

/// Appends controls for toggling and styling a current-date border.
fn append_current_date_border_controls(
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
            update_current_date_object(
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
    connect_current_date_border_change(
        &color,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        canvas.clone(),
        width.clone(),
    );
    connect_current_date_border_width_change(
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

/// Connects a style toggle to one boolean current-date style field.
fn connect_current_date_style_toggle<F>(
    button: &gtk::ToggleButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut CurrentDateObjectV1, bool) + 'static,
{
    button.connect_toggled(move |button| {
        update_current_date_object(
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

/// Connects the border color entry to the selected current-date border.
fn connect_current_date_border_change(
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
        update_current_date_object(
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

/// Connects the border width control to the selected current-date border.
fn connect_current_date_border_width_change(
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
        update_current_date_object(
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

/// Updates one selected current-date object and records a reversible edit.
fn update_current_date_object<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut CurrentDateObjectV1),
{
    let edit = update_current_date_object_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateCurrentDate {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected current-date object and returns the before/after snapshots if it changed.
fn update_current_date_object_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, CurrentDateObjectV1, CurrentDateObjectV1)>
where
    F: FnOnce(&mut CurrentDateObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::CurrentDate(current_date) = &mut object.kind {
        let before = current_date.clone();
        update(current_date);
        if before != *current_date {
            return Some((page_id, before, current_date.clone()));
        }
    }
    None
}

/// Updates one selected image frame and records a reversible image-frame edit.
fn update_image_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut ImageFrameObjectV1),
{
    let edit = update_image_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateImageFrame {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected image frame and returns the before/after snapshots if it changed.
fn update_image_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, ImageFrameObjectV1, ImageFrameObjectV1)>
where
    F: FnOnce(&mut ImageFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::ImageFrame(image_frame) = &mut object.kind {
        let before = image_frame.clone();
        update(image_frame);
        if before != *image_frame {
            return Some((page_id, before, image_frame.clone()));
        }
    }
    None
}

/// Replaces the image-frame payload while leaving the shared object frame unchanged.
fn set_image_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    image_frame: ImageFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
        if matches!(object.kind, PageObjectKindV1::ImageFrame(_)) {
            object.kind = PageObjectKindV1::ImageFrame(image_frame);
        }
    }
}

/// Builds mutually-exclusive icon buttons for current-date alignment.
fn build_current_date_alignment_controls(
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
            update_current_date_object(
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

/// Updates one selected query-table object and records a reversible query-table edit.
fn update_query_table_frame<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    update: F,
) where
    F: FnOnce(&mut QueryTableFrameObjectV1),
{
    let edit = update_query_table_frame_without_recording(objects, object_id, update);
    if let Some((page_id, before, after)) = edit {
        record_page_editor_edit(
            history,
            history_changed,
            PageEditorEdit::UpdateQueryTable {
                page_id,
                object_id: object_id.to_string(),
                before,
                after,
            },
        );
        objects_changed();
    }
}

/// Updates one selected query-table object and returns the before/after snapshots if it changed.
fn update_query_table_frame_without_recording<F>(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    update: F,
) -> Option<(String, QueryTableFrameObjectV1, QueryTableFrameObjectV1)>
where
    F: FnOnce(&mut QueryTableFrameObjectV1),
{
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return None;
    };
    let page_id = object.page_id.clone();
    if let PageObjectKindV1::QueryTable(query_table) = &mut object.kind {
        let before = query_table.clone();
        update(query_table);
        if before != *query_table {
            return Some((page_id, before, query_table.clone()));
        }
    }
    None
}

/// Replaces the query-table payload while leaving the shared object frame unchanged.
fn set_query_table_frame_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    query_table: QueryTableFrameObjectV1,
) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
        if matches!(object.kind, PageObjectKindV1::QueryTable(_)) {
            object.kind = PageObjectKindV1::QueryTable(query_table);
        }
    }
}

/// Identifies which nested query-table child type is selected.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum QueryTableChildKindV1 {
    /// Header cell styling target.
    HeaderCell,
    /// Body column styling target.
    Column,
}

impl QueryTableChildKindV1 {
    /// Returns the UI label for one nested query-table child type.
    fn label(self) -> &'static str {
        match self {
            Self::HeaderCell => "Header Cell",
            Self::Column => "Column",
        }
    }
}

/// Stores the selected query-table child scope for one widget.
#[derive(Clone, Debug, PartialEq, Eq)]
struct QueryTableChildSelectionV1 {
    /// Child kind that is currently being edited.
    kind: QueryTableChildKindV1,
    /// Stable column indices selected in display order.
    column_indices: Vec<usize>,
}

/// Returns the selected child scope for one query table, if the selection is nested.
fn query_table_child_selection(
    selection_state: &SelectionStateV1,
    widget_id: &str,
) -> Option<QueryTableChildSelectionV1> {
    let mut kind = None;
    let mut column_indices = Vec::new();

    for target in selection_state.selected_targets() {
        let SelectionTargetV1::SubComponent {
            widget_id: target_widget_id,
            component_id,
        } = target
        else {
            continue;
        };
        if target_widget_id != widget_id {
            continue;
        }
        let Some((group, index_text)) = component_id.split_once(':') else {
            continue;
        };
        let Ok(index) = index_text.parse::<usize>() else {
            continue;
        };
        let current_kind = match group {
            "header" => QueryTableChildKindV1::HeaderCell,
            "column" => QueryTableChildKindV1::Column,
            _ => continue,
        };
        kind.get_or_insert(current_kind);
        if kind == Some(current_kind) {
            column_indices.push(index);
        }
    }

    let kind = kind?;
    if column_indices.is_empty() {
        return None;
    }
    Some(QueryTableChildSelectionV1 {
        kind,
        column_indices,
    })
}

/// Returns the table column style preference for one query-table child type.
fn query_table_column_style<'a>(
    column: &'a QueryTableColumnV1,
    kind: QueryTableChildKindV1,
) -> &'a TableTextStylePreference {
    match kind {
        QueryTableChildKindV1::HeaderCell => &column.header_style,
        QueryTableChildKindV1::Column => &column.body_style,
    }
}

/// Returns the table column style preference for one query-table child type, mutably.
fn query_table_column_style_mut<'a>(
    column: &'a mut QueryTableColumnV1,
    kind: QueryTableChildKindV1,
) -> &'a mut TableTextStylePreference {
    match kind {
        QueryTableChildKindV1::HeaderCell => &mut column.header_style,
        QueryTableChildKindV1::Column => &mut column.body_style,
    }
}

/// Applies one query-table child edit to every selected column in the current scope.
fn update_query_table_child_styles(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: &Rc<dyn Fn()>,
    object_id: &str,
    selection: &QueryTableChildSelectionV1,
    update: impl Fn(&mut TableTextStylePreference) + Clone,
) {
    let selected_indices = selection.column_indices.clone();
    update_query_table_frame(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        move |query_table| {
            for index in &selected_indices {
                let Some(column) = query_table.table.columns.get_mut(*index) else {
                    continue;
                };
                let style = query_table_column_style_mut(column, selection.kind);
                style.enabled = true;
                update(style);
            }
        },
    );
}

/// Returns the stored style values for all selected query-table child columns.
fn query_table_child_style_values(
    query_table: &QueryTableFrameObjectV1,
    selection: &QueryTableChildSelectionV1,
) -> Vec<Option<TableTextStylePreference>> {
    selection
        .column_indices
        .iter()
        .map(|index| {
            query_table
                .table
                .columns
                .get(*index)
                .map(|column| query_table_column_style(column, selection.kind).clone())
        })
        .collect()
}

/// Returns the child-label text shown in the breadcrumb and selection tree.
fn query_table_child_kind_label(selected_targets: &[SelectionTargetV1]) -> &'static str {
    for target in selected_targets {
        let SelectionTargetV1::SubComponent { component_id, .. } = target else {
            continue;
        };
        let Some((group, _)) = component_id.split_once(':') else {
            continue;
        };
        return match group {
            "header" => QueryTableChildKindV1::HeaderCell.label(),
            "column" => QueryTableChildKindV1::Column.label(),
            _ => "Child Component",
        };
    }
    "Child Component"
}

/// Builds the breadcrumb label shown for one query-table child type.
fn query_table_child_breadcrumb_label(kind: &QueryTableChildKindV1) -> gtk::Label {
    let label = gtk::Label::new(Some(kind.label()));
    label.set_xalign(0.0);
    label.add_css_class("heading");
    label
}

/// Restores one hidden query-table column to the far right of the visible list.
fn restore_hidden_query_table_column_to_far_right(
    query_table: &mut QueryTableFrameObjectV1,
    column_id: &str,
) -> bool {
    let Some(current_index) = query_table
        .table
        .columns
        .iter()
        .position(|candidate| candidate.id == column_id)
    else {
        return false;
    };

    let mut restored = query_table.table.columns.remove(current_index);
    restored.visible = true;
    query_table.table.columns.push(restored);
    true
}

/// Appends the nested child-style controls used by the query-table inspector.
fn append_query_table_style_controls(
    root: &gtk::Box,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    font_family_state: SelectionPropertyStateV1<String>,
    font_size_state: SelectionPropertyStateV1<f64>,
    bold_state: SelectionPropertyStateV1<bool>,
    italic_state: SelectionPropertyStateV1<bool>,
    underline_state: SelectionPropertyStateV1<bool>,
    font_color_state: SelectionPropertyStateV1<String>,
    background_color_state: SelectionPropertyStateV1<String>,
    alignment_state: SelectionPropertyStateV1<TextAlignmentV1>,
    canvas: gtk::DrawingArea,
) {
    root.append(&field_label("Font Family"));
    let font_family_objects = objects.clone();
    let font_family_history = history.clone();
    let font_family_history_changed = history_changed.clone();
    let font_family_objects_changed = objects_changed.clone();
    let font_family_object_id = object_id.clone();
    let font_family_selection = selection.clone();
    let font_family_canvas = canvas.clone();
    root.append(&build_query_table_text_entry(
        font_family_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_family_objects,
                &font_family_history,
                &font_family_history_changed,
                &font_family_objects_changed,
                &font_family_object_id,
                &font_family_selection,
                move |style| {
                    let trimmed = value.trim();
                    style.style.font_family = if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    };
                },
            );
            font_family_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Font Size"));
    let font_size_objects = objects.clone();
    let font_size_history = history.clone();
    let font_size_history_changed = history_changed.clone();
    let font_size_objects_changed = objects_changed.clone();
    let font_size_object_id = object_id.clone();
    let font_size_selection = selection.clone();
    let font_size_canvas = canvas.clone();
    root.append(&build_query_table_float_entry(
        font_size_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_size_objects,
                &font_size_history,
                &font_size_history_changed,
                &font_size_objects_changed,
                &font_size_object_id,
                &font_size_selection,
                move |style| {
                    style.style.size_pt = if value > 0.0 { Some(value) } else { None };
                },
            );
            font_size_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Style"));
    let style_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let bold = gtk::CheckButton::with_label("B");
    let italic = gtk::CheckButton::with_label("I");
    let underline = gtk::CheckButton::with_label("U");
    let bold_is_mixed = bold_state.is_mixed();
    match &bold_state {
        SelectionPropertyStateV1::Exact(value) => bold.set_active(*value),
        SelectionPropertyStateV1::Mixed if bold_is_mixed => bold.set_inconsistent(true),
        _ => bold.set_sensitive(false),
    }
    let italic_is_mixed = italic_state.is_mixed();
    match &italic_state {
        SelectionPropertyStateV1::Exact(value) => italic.set_active(*value),
        SelectionPropertyStateV1::Mixed if italic_is_mixed => italic.set_inconsistent(true),
        _ => italic.set_sensitive(false),
    }
    let underline_is_mixed = underline_state.is_mixed();
    match &underline_state {
        SelectionPropertyStateV1::Exact(value) => underline.set_active(*value),
        SelectionPropertyStateV1::Mixed if underline_is_mixed => underline.set_inconsistent(true),
        _ => underline.set_sensitive(false),
    }
    connect_query_table_style_toggle(
        &bold,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.bold = value,
    );
    connect_query_table_style_toggle(
        &italic,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.italic = value,
    );
    connect_query_table_style_toggle(
        &underline,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        canvas.clone(),
        |style, value| style.style.underline = value,
    );
    style_row.append(&bold);
    style_row.append(&italic);
    style_row.append(&underline);
    root.append(&style_row);

    root.append(&field_label("Font Color"));
    let font_color_objects = objects.clone();
    let font_color_history = history.clone();
    let font_color_history_changed = history_changed.clone();
    let font_color_objects_changed = objects_changed.clone();
    let font_color_object_id = object_id.clone();
    let font_color_selection = selection.clone();
    let font_color_canvas = canvas.clone();
    root.append(&build_query_table_color_entry(
        font_color_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &font_color_objects,
                &font_color_history,
                &font_color_history_changed,
                &font_color_objects_changed,
                &font_color_object_id,
                &font_color_selection,
                move |style| {
                    style.style.text_color = value.clone();
                },
            );
            font_color_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Background Color"));
    let background_color_objects = objects.clone();
    let background_color_history = history.clone();
    let background_color_history_changed = history_changed.clone();
    let background_color_objects_changed = objects_changed.clone();
    let background_color_object_id = object_id.clone();
    let background_color_selection = selection.clone();
    let background_color_canvas = canvas.clone();
    root.append(&build_query_table_color_entry(
        background_color_state,
        "varies",
        move |value| {
            update_query_table_child_styles(
                &background_color_objects,
                &background_color_history,
                &background_color_history_changed,
                &background_color_objects_changed,
                &background_color_object_id,
                &background_color_selection,
                move |style| {
                    style.style.background_color = value.clone();
                },
            );
            background_color_canvas.queue_draw();
        },
    ));

    root.append(&field_label("Alignment"));
    root.append(&build_query_table_alignment_controls(
        objects,
        history,
        history_changed,
        objects_changed,
        object_id,
        selection,
        alignment_state,
        canvas,
    ));
}

/// Builds one text entry for a nested query-table child property.
fn build_query_table_text_entry(
    state: SelectionPropertyStateV1<String>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(String) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) => entry.set_text(&value),
        SelectionPropertyStateV1::Mixed => entry.set_placeholder_text(Some(mixed_placeholder)),
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        on_changed(entry.text().to_string());
    });
    entry
}

/// Builds one numeric entry for a nested query-table child property.
fn build_query_table_float_entry(
    state: SelectionPropertyStateV1<f64>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(f64) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) if value > 0.0 => {
            entry.set_text(&format!("{value:.2}"));
        }
        SelectionPropertyStateV1::Exact(_) => {}
        SelectionPropertyStateV1::Mixed => entry.set_placeholder_text(Some(mixed_placeholder)),
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let text = entry.text();
        let trimmed = text.trim();
        if trimmed.is_empty() {
            on_changed(0.0);
            return;
        }
        let Ok(value) = trimmed.parse::<f64>() else {
            return;
        };
        on_changed(value);
    });
    entry
}

/// Builds one color entry for a nested query-table child property.
fn build_query_table_color_entry(
    state: SelectionPropertyStateV1<String>,
    mixed_placeholder: &'static str,
    on_changed: impl Fn(String) + Clone + 'static,
) -> gtk::Entry {
    let entry = gtk::Entry::new();
    match state {
        SelectionPropertyStateV1::Exact(value) => entry.set_text(&value),
        SelectionPropertyStateV1::Mixed => entry.set_placeholder_text(Some(mixed_placeholder)),
        SelectionPropertyStateV1::Unsupported => {
            entry.set_placeholder_text(Some("unsupported"));
            entry.set_sensitive(false);
        }
    }
    entry.connect_changed(move |entry| {
        let value = entry.text().to_string();
        if parse_hex_color(&value).is_none() {
            return;
        }
        on_changed(value);
    });
    entry
}

/// Builds mutually exclusive alignment controls for nested query-table styling.
fn build_query_table_alignment_controls(
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    selected_alignment: SelectionPropertyStateV1<TextAlignmentV1>,
    canvas: gtk::DrawingArea,
) -> gtk::Box {
    let align_row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let alignment_value = selected_alignment.exact_value().copied();
    if selected_alignment.is_mixed() {
        let label = gtk::Label::new(Some("varies"));
        label.add_css_class("dim-label");
        align_row.append(&label);
    }
    let buttons = Rc::new(vec![
        alignment_button(
            "format-justify-left-symbolic",
            "Align left",
            alignment_value == Some(TextAlignmentV1::Left),
        ),
        alignment_button(
            "format-justify-center-symbolic",
            "Align center",
            alignment_value == Some(TextAlignmentV1::Center),
        ),
        alignment_button(
            "format-justify-right-symbolic",
            "Align right",
            alignment_value == Some(TextAlignmentV1::Right),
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
        let selection = selection.clone();
        let canvas = canvas.clone();
        button.connect_clicked(move |_| {
            for (button_index, button) in buttons_for_click.iter().enumerate() {
                button.set_active(button_index == index);
            }
            update_query_table_child_styles(
                &objects,
                &history,
                &history_changed,
                &objects_changed,
                &object_id,
                &selection,
                move |style| {
                    style.style.alignment = alignment;
                },
            );
            canvas.queue_draw();
        });
        align_row.append(&button);
    }

    align_row
}

/// Connects a boolean toggle to every selected query-table child style.
fn connect_query_table_style_toggle<F>(
    button: &gtk::CheckButton,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    selection: QueryTableChildSelectionV1,
    canvas: gtk::DrawingArea,
    apply: F,
) where
    F: Fn(&mut TableTextStylePreference, bool) + Clone + 'static,
{
    button.connect_toggled(move |button| {
        let active = button.is_active();
        update_query_table_child_styles(
            &objects,
            &history,
            &history_changed,
            &objects_changed,
            &object_id,
            &selection,
            {
                let apply = apply.clone();
                move |style| apply(style, active)
            },
        );
        canvas.queue_draw();
    });
}

/// Builds the top-level inspector controls for a query-table widget.
fn build_query_table_widget_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    query_table: QueryTableFrameObjectV1,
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

    let title = gtk::Label::new(Some("Query Table"));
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

    root.append(&field_label("Hidden Columns"));
    let hidden_columns = query_table
        .table
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| !column.visible)
        .map(|(index, column)| (index, column.clone()))
        .collect::<Vec<_>>();
    if hidden_columns.is_empty() {
        let label = gtk::Label::new(Some("No hidden columns"));
        label.set_xalign(0.0);
        label.add_css_class("dim-label");
        root.append(&label);
    } else {
        for (index, column) in hidden_columns {
            let row = gtk::Box::new(gtk::Orientation::Horizontal, 6);
            row.set_hexpand(true);
            let label = gtk::Label::new(Some(&widget_tree::query_table_child_label(
                "Hidden",
                &column,
                index,
            )));
            label.set_hexpand(true);
            label.set_xalign(0.0);
            let restore = gtk::Button::with_label("Restore");
            {
                let objects = objects.clone();
                let history = history.clone();
                let history_changed = history_changed.clone();
                let objects_changed = objects_changed.clone();
                let object_id = object_id.clone();
                let canvas = canvas.clone();
                restore.connect_clicked(move |_| {
                    update_query_table_frame(
                        &objects,
                        &history,
                        &history_changed,
                        &objects_changed,
                        &object_id,
                        |query_table| {
                            restore_hidden_query_table_column_to_far_right(
                                query_table,
                                &column.id,
                            );
                        },
                    );
                    canvas.queue_draw();
                });
            }
            row.append(&label);
            row.append(&restore);
            root.append(&row);
        }
    }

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

/// Builds the nested inspector controls for a query-table child selection.
fn build_query_table_child_inspector(
    host: &gtk::Box,
    state: Rc<RefCell<EditorViewportState>>,
    objects: Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: Rc<RefCell<SelectionStateV1>>,
    assets: Rc<RefCell<ReportAssetsV1>>,
    attachments: Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<PathBuf>,
    assets_changed: Rc<dyn Fn()>,
    attachments_changed: Rc<dyn Fn()>,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: Rc<dyn Fn(bool, bool, bool)>,
    objects_changed: Rc<dyn Fn()>,
    object_id: String,
    object_frame: PageFrameV1,
    query_table: QueryTableFrameObjectV1,
    canvas: gtk::DrawingArea,
    selected_targets: Vec<SelectionTargetV1>,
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

    let breadcrumb = gtk::Box::new(gtk::Orientation::Horizontal, 6);
    let back = gtk::Button::with_label("Query Table");
    back.add_css_class("link");
    {
        let selection_state = selection_state.clone();
        let object_id = object_id.clone();
        let state = state.clone();
        let objects = objects.clone();
        let assets = assets.clone();
        let attachments = attachments.clone();
        let report_file_path = report_file_path.clone();
        let assets_changed = assets_changed.clone();
        let attachments_changed = attachments_changed.clone();
        let history = history.clone();
        let history_changed = history_changed.clone();
        let objects_changed = objects_changed.clone();
        let host = host.clone();
        let canvas = canvas.clone();
        back.connect_clicked(move |_| {
            selection_state.borrow_mut().replace(SelectionTargetV1::Widget {
                widget_id: object_id.clone(),
            });
            show_selected_object_inspector(
                &host,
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
                canvas.clone(),
            );
        });
    }
    breadcrumb.append(&back);
    breadcrumb.append(&gtk::Label::new(Some(">")));
    breadcrumb.append(&gtk::Label::new(Some(query_table_child_kind_label(
        &selected_targets,
    ))));
    root.append(&breadcrumb);

    let Some(selection) = query_table_child_selection(&selection_state.borrow(), &object_id) else {
        let label = gtk::Label::new(Some("No query-table child selected"));
        label.add_css_class("dim-label");
        root.append(&label);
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
        return;
    };

    let selected_styles = query_table_child_style_values(&query_table, &selection);
    let font_families = selected_styles
        .iter()
        .map(|style| {
            style
                .as_ref()
                .map(|style| style.style.font_family.clone().unwrap_or_default())
        })
        .collect::<Vec<_>>();
    let font_sizes = selected_styles
        .iter()
        .map(|style| {
            style
                .as_ref()
                .map(|style| style.style.size_pt.unwrap_or(0.0))
        })
        .collect::<Vec<_>>();
    let bold_values = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.bold))
        .collect::<Vec<_>>();
    let italic_values = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.italic))
        .collect::<Vec<_>>();
    let underline_values = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.underline))
        .collect::<Vec<_>>();
    let font_colors = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.text_color.clone()))
        .collect::<Vec<_>>();
    let background_colors = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.background_color.clone()))
        .collect::<Vec<_>>();
    let alignments = selected_styles
        .iter()
        .map(|style| style.as_ref().map(|style| style.style.alignment))
        .collect::<Vec<_>>();

    let font_family_state = SelectionPropertyStateV1::from_values(&font_families);
    let font_size_state = SelectionPropertyStateV1::from_values(&font_sizes);
    let bold_state = SelectionPropertyStateV1::from_values(&bold_values);
    let italic_state = SelectionPropertyStateV1::from_values(&italic_values);
    let underline_state = SelectionPropertyStateV1::from_values(&underline_values);
    let font_color_state = SelectionPropertyStateV1::from_values(&font_colors);
    let background_color_state = SelectionPropertyStateV1::from_values(&background_colors);
    let alignment_state = SelectionPropertyStateV1::from_values(&alignments);

    root.append(&query_table_child_breadcrumb_label(&selection.kind));
    append_query_table_style_controls(
        &root,
        objects.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        object_id.clone(),
        selection.clone(),
        font_family_state,
        font_size_state,
        bold_state,
        italic_state,
        underline_state,
        font_color_state,
        background_color_state,
        alignment_state,
        canvas.clone(),
    );
    root.append(&field_label("Border"));
    let border = gtk::Label::new(Some("Border controls coming soon"));
    border.set_xalign(0.0);
    border.add_css_class("dim-label");
    root.append(&border);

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
    assets: &Rc<RefCell<ReportAssetsV1>>,
    attachments: &Rc<RefCell<ReportAttachmentsV1>>,
    assets_changed: &Rc<dyn Fn()>,
    attachments_changed: &Rc<dyn Fn()>,
    inspector_host: &gtk::Box,
    canvas: &gtk::DrawingArea,
    objects_changed: &Rc<dyn Fn()>,
    report_file_path: Option<&Path>,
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
            assets,
            attachments,
            report_file_path,
            assets_changed,
            attachments_changed,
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
    assets: &Rc<RefCell<ReportAssetsV1>>,
    attachments: &Rc<RefCell<ReportAttachmentsV1>>,
    assets_changed: &Rc<dyn Fn()>,
    attachments_changed: &Rc<dyn Fn()>,
    inspector_host: &gtk::Box,
    canvas: &gtk::DrawingArea,
    objects_changed: &Rc<dyn Fn()>,
    report_file_path: Option<&Path>,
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
            assets,
            attachments,
            report_file_path,
            assets_changed,
            attachments_changed,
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
        PageEditorEdit::UpdateCurrentDate {
            object_id, after, ..
        } => set_current_date_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateImageFrame {
            object_id, after, ..
        } => set_image_frame_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateQueryTable {
            object_id, after, ..
        } => set_query_table_frame_snapshot(objects, object_id, after.clone()),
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
        PageEditorEdit::UpdateCurrentDate {
            object_id, before, ..
        } => set_current_date_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateImageFrame {
            object_id, before, ..
        } => set_image_frame_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateQueryTable {
            object_id, before, ..
        } => set_query_table_frame_snapshot(objects, object_id, before.clone()),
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
    assets: &Rc<RefCell<ReportAssetsV1>>,
    attachments: &Rc<RefCell<ReportAttachmentsV1>>,
    report_file_path: Option<&Path>,
    assets_changed: &Rc<dyn Fn()>,
    attachments_changed: &Rc<dyn Fn()>,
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
                assets.clone(),
                attachments.clone(),
                report_file_path.map(PathBuf::from),
                assets_changed.clone(),
                attachments_changed.clone(),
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

/// Appends a newly created page widget to the current page and refreshes the editor state.
fn add_widget_to_page(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    objects_changed: &Rc<dyn Fn()>,
    area: &gtk::DrawingArea,
    page_id: &str,
    kind: PageWidgetCreationKindV1,
) -> bool {
    let object = create_new_page_widget(objects.borrow().as_slice(), page_id, kind);
    objects.borrow_mut().push(object.clone());
    selection_state.borrow_mut().replace(SelectionTargetV1::Widget {
        widget_id: object.id.clone(),
    });
    objects_changed();
    area.queue_draw();
    true
}

/// Moves the selected widget up or down in z order.
fn move_selected_widget_z_index(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionStateV1>>,
    objects_changed: &Rc<dyn Fn()>,
    area: &gtk::DrawingArea,
    delta: i32,
) -> bool {
    if !selection_state.borrow().is_single_selection() {
        return false;
    }
    let Some(widget_id) = selection_state.borrow().primary_widget_id().map(ToString::to_string)
    else {
        return false;
    };
    let mut objects = objects.borrow_mut();
    let Some(current_index) = objects.iter().position(|object| object.id == widget_id) else {
        return false;
    };
    let mut order = objects.clone();
    order.sort_by(|a, b| a.z_index.cmp(&b.z_index).then_with(|| a.id.cmp(&b.id)));
    let Some(position) = order.iter().position(|object| object.id == widget_id) else {
        return false;
    };
    let next_position = if delta > 0 {
        (position + 1).min(order.len().saturating_sub(1))
    } else {
        position.saturating_sub(1)
    };
    if next_position == position {
        return false;
    }
    order.swap(position, next_position);
    for (z_index, object) in order.iter_mut().enumerate() {
        object.z_index = z_index as i32;
    }
    *objects = order;
    let _ = current_index;
    objects_changed();
    area.queue_draw();
    true
}

/// Creates a new page widget using the default placement rules for the editor.
fn create_new_page_widget(
    existing_objects: &[PageObjectV1],
    page_id: &str,
    kind: PageWidgetCreationKindV1,
) -> PageObjectV1 {
    let next_index = existing_objects
        .iter()
        .filter_map(|object| object.id.rsplit_once('-').and_then(|(_, suffix)| suffix.parse::<u64>().ok()))
        .max()
        .map(|value| value + 1)
        .unwrap_or(1);
    let object_id = format!("widget-{next_index}");
    let bounds = match kind {
        PageWidgetCreationKindV1::Text => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(180.0),
            LengthV1::points(36.0),
        ),
        PageWidgetCreationKindV1::CurrentDate => RectV1::new(
            LengthV1::points(396.0),
            LengthV1::points(24.0),
            LengthV1::points(180.0),
            LengthV1::points(24.0),
        ),
        PageWidgetCreationKindV1::Line => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(540.0),
            LengthV1::points(1.0),
        ),
        PageWidgetCreationKindV1::Image => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(120.0),
            LengthV1::points(120.0),
        ),
        PageWidgetCreationKindV1::QueryTable => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(540.0),
            LengthV1::points(360.0),
        ),
    };
    let widget_kind = match kind {
        PageWidgetCreationKindV1::Text => {
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(String::new()))
        }
        PageWidgetCreationKindV1::CurrentDate => PageObjectKindV1::CurrentDate(
            CurrentDateObjectV1::new(Some("%Y-%m-%d %H:%M".to_string())),
        ),
        PageWidgetCreationKindV1::Line => PageObjectKindV1::Line(LineObjectV1::horizontal(
            bounds.y,
            bounds.x,
            LengthV1::points(bounds.x.value + bounds.width.value),
            StrokeV1::default(),
        )),
        PageWidgetCreationKindV1::Image => {
            PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
                asset_id: None,
                source: ImageSourceV1::Embedded {
                    attachment_hash: String::new(),
                },
                background_color: None,
                opacity_percent: 100,
                fit_mode: Default::default(),
            })
        }
        PageWidgetCreationKindV1::QueryTable => PageObjectKindV1::QueryTable(
            QueryTableFrameObjectV1 {
                query_name: String::new(),
                table: QueryTableObjectV1::new(),
            },
        ),
    };
    let mut object = PageObjectV1::new(object_id, page_id.to_string(), bounds, widget_kind);
    object.z_index = existing_objects.iter().map(|object| object.z_index).max().unwrap_or(0) + 1;
    object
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

/// Replaces the current-date payload for one object when it is still a current-date widget.
fn set_current_date_snapshot(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    current_date: CurrentDateObjectV1,
) {
    let mut objects = objects.borrow_mut();
    let Some(object) = objects.iter_mut().find(|object| object.id == object_id) else {
        return;
    };
    if let PageObjectKindV1::CurrentDate(saved_current_date) = &mut object.kind {
        *saved_current_date = current_date;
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

/// Applies the configured snapping rules to one drag rectangle.
fn snap_drag_rect(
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
fn snap_moving_rect(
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
        /*
         * Grid snapping should follow the selected origin point so the user
         * sees the actual anchor they are dragging, not just the top-left
         * corner of the object.
         */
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
fn snap_resizing_rect(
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
        if matches!(handle, ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest) {
            left = snap_value_to_step(left, step);
        }
        if matches!(handle, ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast) {
            right = snap_value_to_step(right, step);
        }
        if matches!(handle, ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast) {
            top = snap_value_to_step(top, step);
        }
        if matches!(handle, ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast) {
            bottom = snap_value_to_step(bottom, step);
        }
    }
    if behavior.snap_to_objects {
        if matches!(handle, ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest) {
            left = snap_position_to_object_edges(left, &edges.horizontal, tolerance).unwrap_or(left);
        }
        if matches!(handle, ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast) {
            right = snap_position_to_object_edges(right, &edges.horizontal, tolerance).unwrap_or(right);
        }
        if matches!(handle, ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast) {
            top = snap_position_to_object_edges(top, &edges.vertical, tolerance).unwrap_or(top);
        }
        if matches!(handle, ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast) {
            bottom = snap_position_to_object_edges(bottom, &edges.vertical, tolerance).unwrap_or(bottom);
        }
    }
    if behavior.snap_to_margins {
        let page_left = length_to_points(page_setup.margins.left);
        let page_top = length_to_points(page_setup.margins.top);
        let page_right =
            (page_width_points(page_setup) - length_to_points(page_setup.margins.right)).max(0.0);
        let page_bottom =
            (page_height_points(page_setup) - length_to_points(page_setup.margins.bottom)).max(0.0);
        if matches!(handle, ResizeHandle::West | ResizeHandle::NorthWest | ResizeHandle::SouthWest) {
            left = snap_margin_axis(left, page_left, inside_tolerance, outside_tolerance, true);
        }
        if matches!(handle, ResizeHandle::North | ResizeHandle::NorthWest | ResizeHandle::NorthEast) {
            top = snap_margin_axis(top, page_top, inside_tolerance, outside_tolerance, true);
        }
        if matches!(handle, ResizeHandle::East | ResizeHandle::NorthEast | ResizeHandle::SouthEast) {
            right = snap_margin_axis(right, page_right, inside_tolerance, outside_tolerance, false);
        }
        if matches!(handle, ResizeHandle::South | ResizeHandle::SouthWest | ResizeHandle::SouthEast) {
            bottom = snap_margin_axis(bottom, page_bottom, inside_tolerance, outside_tolerance, false);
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
fn page_width_points(setup: &PageSetupV1) -> f64 {
    match &setup.paper_size {
        crate::state::PaperSizeV1::Letter => 612.0,
        crate::state::PaperSizeV1::Custom { width, .. } => length_to_points(*width),
    }
}

/// Returns the page height in points for one page setup.
fn page_height_points(setup: &PageSetupV1) -> f64 {
    match &setup.paper_size {
        crate::state::PaperSizeV1::Letter => 792.0,
        crate::state::PaperSizeV1::Custom { height, .. } => length_to_points(*height),
    }
}

/// Rounds one value to the nearest grid step.
fn snap_value_to_step(value: f64, step: f64) -> f64 {
    if step <= 0.0 {
        return value;
    }
    (value / step).round() * step
}

/// Snaps one axis toward a margin line using inside and outside resistance bands.
fn snap_margin_axis(
    value: f64,
    target: f64,
    inside_tolerance: f64,
    outside_tolerance: f64,
    is_min_edge: bool,
) -> f64 {
    let distance = value - target;
    if is_min_edge {
        if (0.0..=inside_tolerance).contains(&distance) || (-outside_tolerance..0.0).contains(&distance)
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
fn snap_position_to_object_edges(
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
fn drag_snap_point_for_rect(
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
fn nearby_object_edges(objects: &[PageObjectV1], selected_object_id: &str) -> NearbyObjectEdges {
    let mut edges = NearbyObjectEdges::default();
    for object in objects.iter().filter(|object| object.id != selected_object_id && object.visible) {
        let rect = rect_to_points(&object.top_left_rect());
        edges.horizontal.extend([rect.x, rect.x + rect.width]);
        edges.vertical.extend([rect.y, rect.y + rect.height]);
    }
    edges
}

/// Holds the nearby object edges used while snapping.
#[derive(Default)]
struct NearbyObjectEdges {
    horizontal: Vec<f64>,
    vertical: Vec<f64>,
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
    use crate::state::{
        LengthV1, PageObjectKindV1, PageSetupV1, PaperSizeV1, TextFrameObjectV1,
    };
    use super::PageWidgetCreationKindV1;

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
        let state = Rc::new(RefCell::new(EditorViewportState::new(
            PageSetupV1::default(),
            612.0,
            792.0,
        )));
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
        let state = Rc::new(RefCell::new(EditorViewportState::new(
            PageSetupV1::default(),
            612.0,
            792.0,
        )));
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

    /// Confirms the editor snap grid follows metric and US page increments.
    #[test]
    fn grid_snap_uses_metric_and_us_page_increments() {
        /*
         * The snap helper should keep one shared grid policy for each page
         * measurement system so mouse dragging and the preview stay aligned.
         */
        let metric_setup = PageSetupV1 {
            paper_size: PaperSizeV1::Custom {
                width: LengthV1::millimeters(210.0),
                height: LengthV1::millimeters(297.0),
            },
            ..PageSetupV1::default()
        };
        let us_setup = PageSetupV1::default();

        assert!(
            (editor_grid_step_points(&metric_setup) - length_to_points(LengthV1::millimeters(1.0)))
                .abs()
                < 0.01,
            "Metric pages should snap on 1 mm increments."
        );
        assert!(
            (editor_grid_step_points(&us_setup) - length_to_points(LengthV1::inches(1.0 / 8.0)))
                .abs()
                < 0.01,
            "US pages should snap on 1/8 inch increments."
        );
    }

    /// Confirms the margin snap keeps resisting past the margin line while the cursor keeps dragging.
    #[test]
    fn margin_snap_has_inside_and_outside_resistance() {
        /*
         * Margin snapping should be forgiving so the user can reach the edge
         * without fighting the cursor when they overshoot by a little.
         */
        let setup = PageSetupV1::default();
        let inside = length_to_points(LengthV1::millimeters(3.0));
        let outside = length_to_points(LengthV1::millimeters(5.0));
        let target = 100.0;

        assert_eq!(
            snap_margin_axis(target + inside * 0.5, target, inside, outside, true),
            target,
            "The edge should snap while the cursor is still inside the tolerance band."
        );
        assert_eq!(
            snap_margin_axis(target - outside * 0.5, target, inside, outside, true),
            target,
            "The edge should keep snapping even after the cursor overshoots the margin a bit."
        );
        assert_eq!(
            editor_grid_step_points(&setup),
            length_to_points(LengthV1::inches(1.0 / 8.0)),
            "The helper should still report the default US grid step in this test setup."
        );
    }

    /// Confirms move snapping uses the selected origin point instead of the
    /// widget's top-left corner.
    #[test]
    fn move_snap_and_crosshair_follow_selected_origin_point() {
        /*
         * A centered object should snap by its center point and the drag
         * marker should report the same center so the crosshair matches what
         * the user sees in the geometry sidebar.
         */
        let behavior = EditorBehaviorState {
            snap_to_grid: true,
            ..EditorBehaviorState::default()
        };
        let rect = PointRect {
            x: 11.0,
            y: 13.0,
            width: 20.0,
            height: 20.0,
        };
        let snapped = snap_moving_rect(
            &[],
            "widget",
            &PageSetupV1::default(),
            FrameOriginV1::Center,
            &rect,
            &behavior,
            10.0,
        );
        let frame = PageFrameV1::from_top_left_rect_with_origin(rect_from_points(&snapped), FrameOriginV1::Center);

        assert_eq!(
            frame_origin_point(&frame),
            (20.0, 20.0),
            "The move snap should round the selected origin point to the grid, not the top-left corner.",
        );
        assert_eq!(
            drag_snap_point_for_rect(ObjectDragMode::Move, FrameOriginV1::Center, &snapped),
            (20.0, 20.0),
            "The origin crosshair should track the same selected origin point used for move snapping.",
        );
    }

    /// Confirms the editor paints the selected widget after the other widgets.
    #[test]
    fn selected_object_is_drawn_last_in_editor_order() {
        /*
         * The selected object should be lifted visually in the editor without
         * rewriting the saved z-index values in the document model.
         */
        let objects = vec![
            test_object("bottom", 1, point_rect(10.0, 10.0, 60.0, 60.0)),
            test_object("selected", 2, point_rect(20.0, 20.0, 60.0, 60.0)),
            test_object("top", 3, point_rect(30.0, 30.0, 60.0, 60.0)),
        ];
        let ordered = ordered_page_objects_for_draw(&objects, Some("selected"), 0);

        assert_eq!(
            ordered.iter().map(|object| object.id.as_str()).collect::<Vec<_>>(),
            vec!["bottom", "top", "selected"],
            "The editor should paint the selected widget last so it appears above other objects while editing.",
        );
    }

    /// Confirms the add-widget popup can build a current-date widget with the default format.
    #[test]
    fn widget_tree_add_popup_creates_current_date_widget_with_default_format() {
        /*
         * The popup should create a fully usable current-date widget so the
         * page editor does not need a follow-up conversion step.
         */
        let object = create_new_page_widget(
            &[],
            "page-1",
            PageWidgetCreationKindV1::CurrentDate,
        );

        assert!(matches!(object.kind, PageObjectKindV1::CurrentDate(_)));
        let PageObjectKindV1::CurrentDate(current_date) = object.kind else {
            panic!("The add-widget popup should create a current-date object.");
        };
        assert_eq!(
            current_date.format.as_deref(),
            Some("%Y-%m-%d %H:%M"),
            "Current-date widgets should use the same default format as the existing page shell."
        );
    }

    /// Confirms the PNG size heuristic stays on a small floor for tiny images.
    #[test]
    fn estimate_embedded_png_bytes_uses_a_minimum_floor_for_tiny_images() {
        /*
         * A 1x1 image should not collapse to an absurdly tiny estimate. The
         * heuristic needs a floor so the preview stays readable and does not
         * imply zero-cost embedding.
         */
        assert_eq!(
            estimate_embedded_png_bytes_from_dimensions(1, 1),
            8 * 1024,
            "The helper should keep a minimum estimate for tiny PNGs."
        );
    }

    /// Confirms larger dimensions produce a larger PNG size estimate.
    #[test]
    fn estimate_embedded_png_bytes_grows_with_larger_dimensions() {
        /*
         * The estimate only needs to be approximate, but it should still move
         * in the right direction when the pixel dimensions increase.
         */
        let small = estimate_embedded_png_bytes_from_dimensions(320, 240);
        let large = estimate_embedded_png_bytes_from_dimensions(640, 480);

        assert!(
            large > small,
            "A larger embedded image should produce a larger file-size estimate."
        );
    }

    /// Confirms the dimension-only heuristic keeps its formula stable.
    #[test]
    fn estimate_embedded_png_bytes_matches_the_expected_dimension_formula() {
        /*
         * This is intentionally a formula check rather than a snapshot of a
         * whole image encoding pass. The helper is meant to stay cheap and
         * deterministic while the user is typing.
         */
        assert_eq!(
            estimate_embedded_png_bytes_from_dimensions(640, 480),
            197_632,
            "The dimension-only PNG estimate should follow the documented heuristic."
        );
    }

    /// Confirms custom image dimensions are clamped to the source image.
    #[test]
    fn clamp_dimensions_to_source_never_exceeds_the_original_image() {
        /*
         * The custom-size editor must never allow a larger embedded image than
         * the source. This keeps the wizard honest even if the user types or
         * pastes an oversized value into the spin buttons.
         */
        assert_eq!(
            clamp_dimensions_to_source(1200, 900, 800, 600),
            (800, 600),
            "Oversized custom dimensions should be clamped to the source image size."
        );
    }

    /// Confirms custom image dimensions preserve values that are already within bounds.
    #[test]
    fn clamp_dimensions_to_source_preserves_in_bounds_values() {
        /*
         * The clamp should not alter a legal custom size. This lets the user
         * choose smaller embedded sizes without the editor second-guessing the
         * final dimensions.
         */
        assert_eq!(
            clamp_dimensions_to_source(640, 360, 800, 600),
            (640, 360),
            "Valid custom dimensions should remain unchanged."
        );
    }

    /// Confirms relative image paths are generated from the saved report directory.
    #[test]
    fn relative_path_from_uses_the_report_directory_as_the_base() {
        /*
         * The link wizard needs the image path to stay relative to the saved
         * report file, not the current working directory. This keeps linked
         * image paths portable when the report and the image live under the
         * same parent folder.
         */
        let report_dir = Path::new("/home/user/reports");
        let image_path = Path::new("/home/user/reports/images/photo.png");

        assert_eq!(
            relative_path_from(report_dir, image_path),
            PathBuf::from("images/photo.png"),
            "The helper should strip the shared report directory prefix."
        );
    }

    /// Confirms identical report and image directories collapse to the current directory marker.
    #[test]
    fn relative_path_from_returns_dot_for_same_directory() {
        /*
         * When the image is in the same folder as the report, the relative
         * path should resolve to `.` rather than an empty path segment. That
         * keeps the wizard from producing an ambiguous empty string.
         */
        let report_dir = Path::new("/home/user/reports");
        let image_path = Path::new("/home/user/reports");

        assert_eq!(
            relative_path_from(report_dir, image_path),
            PathBuf::from("."),
            "The helper should return the current-directory marker when nothing needs to change."
        );
    }

    /// Confirms linked image selection falls back to absolute paths until the report has been saved.
    #[test]
    fn linked_image_selection_path_falls_back_to_absolute_when_report_is_unsaved() {
        /*
         * Unsaved reports do not have a stable base directory, so the wizard
         * must not invent a relative path. The safest fallback is the actual
         * file path chosen by the user.
         */
        let selected_path = Path::new("/home/user/images/photo.png");

        assert_eq!(
            linked_image_selection_path(
                selected_path,
                None,
                ImageLinkPathKindV1::Relative
            ),
            "/home/user/images/photo.png",
            "Without a saved report path, the helper should keep the absolute path."
        );
    }

    /// Confirms the breadcrumb helper uses the query-table child kind.
    #[test]
    fn query_table_child_kind_label_reports_header_and_column_labels() {
        let header_target = SelectionTargetV1::SubComponent {
            widget_id: "table-1".to_string(),
            component_id: "header:0".to_string(),
        };
        let column_target = SelectionTargetV1::SubComponent {
            widget_id: "table-1".to_string(),
            component_id: "column:1".to_string(),
        };

        assert_eq!(
            query_table_child_kind_label(&[header_target]),
            "Header Cell",
            "The breadcrumb should name the header-cell child mode explicitly."
        );
        assert_eq!(
            query_table_child_kind_label(&[column_target]),
            "Column",
            "The breadcrumb should name the body-column child mode explicitly."
        );
    }

    /// Confirms restoring a hidden column moves it to the far right of the visible list.
    #[test]
    fn restore_hidden_query_table_column_to_far_right_appends_the_column() {
        /*
         * Hidden columns need to re-enter the table at the far right so the
         * saved order of the existing visible columns stays stable.
         */
        let mut query_table = QueryTableFrameObjectV1 {
            query_name: "Query 1".to_string(),
            table: QueryTableObjectV1 {
                columns: vec![
                    {
                        let mut column = QueryTableColumnV1::field(
                            "visible-1".to_string(),
                            "alpha".to_string(),
                            "Alpha".to_string(),
                        );
                        column.visible = true;
                        column
                    },
                    {
                        let mut column = QueryTableColumnV1::field(
                            "hidden-1".to_string(),
                            "beta".to_string(),
                            "Beta".to_string(),
                        );
                        column.visible = false;
                        column
                    },
                    {
                        let mut column = QueryTableColumnV1::field(
                            "visible-2".to_string(),
                            "gamma".to_string(),
                            "Gamma".to_string(),
                        );
                        column.visible = true;
                        column
                    },
                ],
            },
        };

        assert!(restore_hidden_query_table_column_to_far_right(
            &mut query_table,
            "hidden-1"
        ));
        assert_eq!(
            query_table
                .table
                .columns
                .iter()
                .map(|column| (column.id.as_str(), column.visible))
                .collect::<Vec<_>>(),
            vec![
                ("visible-1", true),
                ("visible-2", true),
                ("hidden-1", true),
            ],
            "Restored columns should become visible and appear at the far right."
        );
    }
}
