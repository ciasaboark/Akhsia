use std::cell::RefCell;
use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::rc::Rc;

use relm4::gtk;
use relm4::gtk::prelude::*;

pub(crate) mod align;
pub(crate) mod canvas;
pub(crate) mod color_section;
pub(crate) mod column_format_controls;
pub(crate) mod column_drag;
pub(crate) mod context_menu;
pub(crate) mod geometry_controls;
pub(crate) mod input;
pub(crate) mod inspector;
pub(crate) mod interaction;
pub(crate) mod origin_picker;
pub(crate) mod panel_rows;
pub(crate) mod page_set_card;
pub(crate) mod page_sets;
pub(crate) mod selection;
pub(crate) mod stack_order;
pub(crate) mod widget_tree;
pub(crate) mod widgets;
pub(crate) mod windows;

use crate::state::{
    CurrentDateObjectV1, DEFAULT_EDIT_HISTORY_LIMIT, EditHistory, ImageFrameObjectV1,
    ImageSourceV1, LengthV1, LineObjectV1, PageDefinitionV1, PageFrameV1, PageLayoutEdit, PageLayoutV1,
    PageObjectKindV1, PageObjectV1, PageSetupV1, QueryResult, QueryTableFrameObjectV1, QueryTableObjectV1, RectV1,
    ReportAssetsV1, ReportAttachmentsV1, StrokeV1, TextFrameObjectV1, WatermarkObjectV1,
};
use crate::ui::WorkspaceInput;
use crate::ui::workspace::page_layout::common::layout_adapter::{
    AvailableQuery, PageSetSummary, available_queries, length_to_points, page_size_points,
};
use crate::ui::workspace::page_layout::editor::canvas::{
    draw_editor_view, update_editor_canvas_extent as canvas_update_editor_canvas_extent,
};
use crate::ui::workspace::page_layout::editor::input::{
    EditorInputProfile, install_editor_input_handlers,
};
use crate::ui::workspace::page_layout::editor::interaction::clear_box_children;
use crate::ui::workspace::page_layout::editor::selection::{SelectionState, SelectionTargetV1};
use crate::ui::workspace::page_layout::editor::widget_tree::PageWidgetCreationKindV1;
use crate::ui::workspace::page_layout::editor::widgets::image::set_image_frame_snapshot;
use crate::ui::workspace::page_layout::editor::widgets::query_table::child::set_query_table_frame_snapshot;
use crate::ui::workspace::page_layout::editor::widgets::watermark::set_watermark_snapshot;

#[cfg(test)]
use crate::state::FrameOriginV1;
#[cfg(test)]
use crate::ui::workspace::page_layout::editor::interaction::{
    PointRect, drag_snap_point_for_rect, hit_test_objects, rect_from_points, select_object_at,
    snap_margin_axis, snap_moving_rect,
};

const FIT_MARGIN_PX: f64 = 32.0;
const INSPECTOR_WIDTH_PX: i32 = 280;
/// How many times as wide as its least the settings panel starts, until the user drags its divider.
const INSPECTOR_START_FACTOR: f64 = 1.3;
const MAX_ZOOM: f64 = 5.0;
pub(crate) const MIN_OBJECT_SIZE_PT: f64 = 4.0;
const MIN_ZOOM: f64 = 0.10;
const PAN_KEY_STEP_PX: f64 = 32.0;
const PAGE_SHADOW_OFFSET_PX: f64 = 8.0;
const ZOOM_STEP: f64 = 1.12;

/// What an editor is editing, which decides what it offers.
///
/// A report's editor works with the report's queries and databases. A template has no report
/// behind it: its widgets cannot be linked to a query or a database, and it keeps its own edit
/// history and commands rather than taking over the report editor's.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub(crate) enum EditorMode {
    #[default]
    Report,
    Template,
}

/// The queries an editor of this kind can link widgets to: the report's as they are now, or none
/// for a template, whatever report happens to be open.
pub(crate) fn queries_for_mode(mode: EditorMode) -> Rc<Vec<AvailableQuery>> {
    match mode {
        EditorMode::Report => available_queries(),
        EditorMode::Template => Rc::new(Vec::new()),
    }
}

thread_local! {
    /// Rebuilds the widget tree and inspector of the open editor.
    static SIDEBAR_REFRESH: RefCell<Option<Rc<dyn Fn()>>> = const { RefCell::new(None) };
    /// Stores callbacks for the currently rendered page editor.
    static ACTIVE_PAGE_EDITOR: RefCell<Option<ActivePageEditor>> = const { RefCell::new(None) };
    /// Undo history of the editor opened last, so a rebuilt view can carry on with it.
    static LAST_EDIT_HISTORY: RefCell<Option<KeptEditHistory>> = const { RefCell::new(None) };
    /// Set while the view is rebuilt, so the next editor for the same page set reuses its history.
    static REUSE_EDIT_HISTORY: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// An editor's undo history together with the page set it belongs to.
struct KeptEditHistory {
    report_id: u64,
    page_id: String,
    history: Rc<RefCell<EditHistory<PageEditorEdit>>>,
}

/// Drops the undo history kept for a rebuilt editor; leaving the editor does not keep it.
pub(crate) fn discard_edit_history() {
    LAST_EDIT_HISTORY.with(|slot| slot.replace(None));
    REUSE_EDIT_HISTORY.with(|flag| flag.set(false));
}

/// Makes the next editor opened for the same page set continue the previous editor's undo history.
///
/// Used when the view is rebuilt behind the user's back, such as after a data refresh.
pub(crate) fn reuse_edit_history_for_next_editor() {
    REUSE_EDIT_HISTORY.with(|flag| flag.set(true));
}

/// Returns the undo history for a new editor: the previous one when a rebuild asked for it.
fn edit_history_for_new_editor(
    report_id: u64,
    page_id: &str,
) -> Rc<RefCell<EditHistory<PageEditorEdit>>> {
    let reuse = REUSE_EDIT_HISTORY.with(|flag| flag.replace(false));
    let kept = LAST_EDIT_HISTORY.with(|slot| {
        slot.borrow()
            .as_ref()
            .filter(|kept| reuse && kept.report_id == report_id && kept.page_id == page_id)
            .map(|kept| kept.history.clone())
    });
    let history = kept
        .unwrap_or_else(|| Rc::new(RefCell::new(EditHistory::new(DEFAULT_EDIT_HISTORY_LIMIT))));
    LAST_EDIT_HISTORY.with(|slot| {
        slot.replace(Some(KeptEditHistory {
            report_id,
            page_id: page_id.to_string(),
            history: history.clone(),
        }));
    });
    history
}

/// Builds the basic page-set editor view for one logical page set.
pub(crate) fn build(
    page_set: PageSetSummary,
    report_id: u64,
    report_title: &str,
    behavior_state: Rc<RefCell<EditorBehaviorState>>,
    input_profile: EditorInputProfile,
    mode: EditorMode,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
) -> (gtk::Widget, ActivePageEditor) {
    let root = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    let widget_tree_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    widget_tree_host.set_width_request(260);
    widget_tree_host.set_size_request(260, -1);
    widget_tree_host.set_hexpand(false);
    widget_tree_host.set_vexpand(true);
    widget_tree_host.set_halign(gtk::Align::Fill);
    widget_tree_host.add_css_class("page-layout-sidebar");

    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_policy(gtk::PolicyType::Never, gtk::PolicyType::Never);
    let inspector_host = gtk::Box::new(gtk::Orientation::Vertical, 0);
    inspector_host.set_width_request(INSPECTOR_WIDTH_PX);
    inspector_host.set_size_request(INSPECTOR_WIDTH_PX, -1);
    inspector_host.set_hexpand(false);
    inspector_host.set_halign(gtk::Align::Fill);
    inspector_host.add_css_class("page-layout-editor-sidebar");
    inspector_host.set_vexpand(true);
    inspector::show_empty_inspector(&inspector_host);
    let assets = page_set.assets.clone();
    let query_result_column_names_by_query_id =
        page_set.query_result_column_names_by_query_id.clone();
    let query_result = page_set.query_result.clone();
    let (page, handle) = build_editor_page(
        page_set,
        report_id,
        report_title.to_string(),
        behavior_state,
        input_profile,
        mode,
        &widget_tree_host,
        &inspector_host,
        assets,
        query_result_column_names_by_query_id,
        query_result,
        input_sender,
        on_objects_changed,
    );
    scroller.set_child(Some(&page));
    // Both side panels can be widened by dragging their dividers, and keep at least their width. The settings
    // panel starts wider than its least, so that the hints and the values beside the controls have room.
    let with_inspector = crate::ui::workspace::split_panel::split_with_side_panel_starting_at(
        "editor-properties",
        &scroller,
        &inspector_host,
        true,
        INSPECTOR_START_FACTOR,
    );
    let with_components = crate::ui::workspace::split_panel::split_with_side_panel(
        "editor-components",
        &with_inspector,
        &widget_tree_host,
        false,
    );
    root.append(&with_components);

    (root.upcast(), handle)
}

/// Clears the active page editor command target when the editor view is not rendered.
pub(crate) fn request_sidebar_refresh() -> bool {
    let refresh = SIDEBAR_REFRESH.with(|slot| slot.borrow().clone());
    match refresh {
        Some(refresh) => {
            refresh();
            true
        }
        None => false,
    }
}

/// Forgets the open editor so shell-level commands stop targeting it.
pub(crate) fn clear_active_page_editor() {
    SIDEBAR_REFRESH.with(|slot| slot.replace(None));
    ACTIVE_PAGE_EDITOR.with(|active_editor| active_editor.replace(None));
}

/// Adds a change made from outside the editor to the undo history it keeps, as one step. Returns whether there was a
/// history for a page that changed.
pub(crate) fn record_outside_edit(report_id: u64, before: Option<&PageLayoutV1>, after: Option<&PageLayoutV1>) -> bool {
    let (Some(before), Some(after)) = (before, after) else { return false };
    LAST_EDIT_HISTORY.with(|slot| {
        let slot = slot.borrow();
        let Some(kept) = slot.as_ref().filter(|kept| kept.report_id == report_id) else { return false };
        let Some(edit) = outside_edit(&kept.page_id, before, after) else { return false };
        kept.history.borrow_mut().record(edit);
        true
    })
}

/// The edit that turns one page of `before` into that of `after`. A changed widget is taken out and put in again.
fn outside_edit(page_id: &str, before: &PageLayoutV1, after: &PageLayoutV1) -> Option<PageEditorEdit> {
    let page = |layout: &PageLayoutV1| layout.page_definitions.iter().find(|page| page.id == page_id).cloned();
    let (old_page, new_page) = (page(before)?, page(after)?);
    let on_page = |layout: &PageLayoutV1| -> Vec<PageObjectV1> {
        layout.objects.iter().filter(|object| object.page_id == page_id).cloned().collect()
    };
    let (old, new) = (on_page(before), on_page(after));
    let mut edits = Vec::new();
    let setup = |page: &PageDefinitionV1, layout: &PageLayoutV1| page.setup.clone().unwrap_or_else(|| layout.page_setup.clone());
    let (old_setup, new_setup) = (setup(&old_page, before), setup(&new_page, after));
    if old_setup != new_setup {
        edits.push(PageEditorEdit::UpdatePageSetup {
            page_id: page_id.to_string(),
            before: old_setup,
            before_size: (old_page.width, old_page.height),
            after: new_setup,
            after_size: (new_page.width, new_page.height),
        });
    }
    // Removals first, from the end, so that every position holds at the time it is used.
    let mut remaining = old.clone();
    for (index, object) in old.iter().enumerate().rev() {
        if !new.contains(object) {
            edits.push(PageEditorEdit::DeleteObject { page_id: page_id.to_string(), object: object.clone(), index });
            remaining.remove(index);
        }
    }
    for (index, object) in new.iter().enumerate() {
        if !remaining.contains(object) {
            let index = index.min(remaining.len());
            edits.push(PageEditorEdit::AddObject { page_id: page_id.to_string(), object: object.clone(), index });
            remaining.insert(index, object.clone());
        }
    }
    PageEditorEdit::batch(edits)
}

/// Requests undo from the currently rendered page editor.
pub(crate) fn undo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .and_then(|editor| editor.undo())
    })
}

/// Requests redo from the currently rendered page editor.
pub(crate) fn redo_active_page_editor() -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .and_then(|editor| editor.redo())
    })
}

/// Marks the active page editor history as saved when it belongs to the report.
pub(crate) fn mark_active_page_editor_saved(report_id: u64) -> Option<(u64, bool, bool, bool)> {
    ACTIVE_PAGE_EDITOR.with(|active_editor| {
        active_editor
            .borrow()
            .as_ref()
            .filter(|editor| editor.report_id == report_id)
            .map(|editor| editor.mark_saved())
    })
}

/// Requests that the currently active page editor redraw its viewport.
pub(crate) fn queue_active_page_editor_redraw() {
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
    input_profile: EditorInputProfile,
    mode: EditorMode,
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    assets: Rc<RefCell<ReportAssetsV1>>,
    query_result_column_names_by_query_id: HashMap<String, Vec<String>>,
    query_result: Option<QueryResult>,
    input_sender: relm4::Sender<WorkspaceInput>,
    on_objects_changed: impl Fn(String, Vec<PageObjectV1>) + Clone + 'static,
) -> (gtk::DrawingArea, ActivePageEditor) {
    let attachments = page_set.attachments.clone();
    let report_file_path = page_set.report_file_path.clone();
    let query_result_column_names = page_set.query_result_column_names.clone();
    let query_result_column_names_by_query_id = query_result_column_names_by_query_id.clone();
    let (page_width, page_height) = page_size_points(&page_set.setup, &page_set.page);
    let state = Rc::new(RefCell::new(EditorViewportState::new(
        page_set.setup.clone(),
        page_width,
        page_height,
    )));
    state.borrow_mut().query_result = query_result.clone().map(Rc::new);
    state.borrow_mut().page_set_name = page_set.name.clone();
    {
        // A report's editor sees the report's queries as they were when it was built; a template
        // has none, so nothing in it can be linked to one.
        let mut viewport = state.borrow_mut();
        viewport.mode = mode;
        viewport.queries = queries_for_mode(mode);
    }
    let objects = Rc::new(RefCell::new(page_set.objects));
    let selection_state = Rc::new(RefCell::new(SelectionState::new()));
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
            
            .filter(|object| match &object.kind {
                PageObjectKindV1::QueryTable(_) => true,
                PageObjectKindV1::Chart(chart) => chart.chart_type.is_some(),
                _ => false,
            })
            .map(|object| object.id.clone())
            .collect::<BTreeSet<_>>(),
    ));
    let page_id = page_set.page_id.clone();
    let page_id_for_objects_changed = page_id.clone();
    let objects_changed: Rc<dyn Fn()> = Rc::new({
        let objects = objects.clone();
        move || {
            on_objects_changed(
                page_id_for_objects_changed.clone(),
                objects.borrow().clone(),
            )
        }
    });
    let history = match mode {
        EditorMode::Report => edit_history_for_new_editor(report_id, &page_id),
        // Every template window keeps its own history.
        EditorMode::Template => Rc::new(RefCell::new(EditHistory::new(DEFAULT_EDIT_HISTORY_LIMIT))),
    };
    // The editor also reports changes of its own settings back through this sender.
    let settings_sender = input_sender.clone();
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
    canvas_update_editor_canvas_extent(&area, page_width, page_height, &objects.borrow());
    area.set_focusable(true);
    area.set_hexpand(true);
    area.set_vexpand(true);
    area.add_css_class("page-layout-editor-page");
    {
        let state = state.clone();
        let objects = objects.clone();
        let attachments = attachments.clone();
        let report_file_path = report_file_path.clone();
        let report_title = report_title.clone();
        let query_result = query_result.clone();
        let behavior_state = behavior_state.clone();
        let area_clone = area.clone();
        area.set_draw_func(move |_, context, width, height| {
            let attachments = attachments.borrow();
            draw_editor_view(
                context,
                width,
                height,
                &state,
                &objects.borrow(),
                &attachments,
                report_file_path.as_deref(),
                &report_title,
                query_result.as_ref(),
                &behavior_state.borrow(),
                &area_clone,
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
        let query_result_column_names_by_query_id =
            query_result_column_names_by_query_id.clone();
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
                query_result_column_names_by_query_id.clone(),
                &report_title,
            );
        })
    };

    if mode == EditorMode::Report {
        let refresh: Rc<dyn Fn()> = refresh_sidebars.clone();
        SIDEBAR_REFRESH.with(|slot| slot.replace(Some(refresh)));
    }

    install_editor_input_handlers(
        input_profile,
        &area,
        state.clone(),
        behavior_state.clone(),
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
    // Right-clicking the selected widget opens its menu.
    context_menu::install_widget_context_menu(
        &area,
        state.clone(),
        objects.clone(),
        selection_state.clone(),
        history.clone(),
        history_changed.clone(),
        objects_changed.clone(),
        refresh_sidebars.clone(),
        settings_sender,
    );
    refresh_sidebars();
    let handle = make_page_editor_handle(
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
        refresh_sidebars.clone(),
        page_id.clone(),
    );
    if mode == EditorMode::Report {
        ACTIVE_PAGE_EDITOR.with(|active_editor| active_editor.replace(Some(handle.clone())));
    }

    (area, handle)
}

/// Stores the current editor viewport transform and selected object.
pub(crate) struct EditorViewportState {
    page_setup: PageSetupV1,
    page_width: f64,
    page_height: f64,
    zoom: f64,
    pan_x: f64,
    pan_y: f64,
    fit_initialized: bool,
    pub(crate) selected_object_id: Option<String>,
    drag_snap_point: Option<(f64, f64)>,
    /// Insertion line shown while a column header is being dragged.
    pub(crate) column_drop: Option<column_drag::ColumnDropIndicator>,
    /// The copy of the column being dragged by its header.
    pub(crate) column_ghost: Option<column_drag::ColumnGhost>,
    /// Header cells or body columns currently selected in a table.
    pub(crate) selected_cells: Option<column_drag::SelectedCells>,
    /// Whether each axis of a line is locked (start and end equal), by object ID: (X, Y).
    pub(crate) line_axis_locks: HashMap<String, (bool, bool)>,
    /// Result of the previous Ctrl+A in a table, so repeated presses keep cycling.
    /// Viewport size at the last draw, to scale the view when the window is resized.
    last_viewport: Option<(f64, f64)>,
    pub(crate) last_select_all: Option<(column_drag::CellGroups, bool)>,
    /// Query result used to measure content for auto-sizing.
    pub(crate) query_result: Option<Rc<QueryResult>>,
    /// Name of the page set being edited, shown by page number widgets that ask for it.
    pub(crate) page_set_name: String,
    /// What the editor is editing.
    pub(crate) mode: EditorMode,
    /// The queries a widget of this editor can be linked to. Empty for a template.
    pub(crate) queries: Rc<Vec<AvailableQuery>>,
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
    /// Shows L-shaped marks at the page margins, like a word processor's text boundaries.
    pub(crate) show_margins: bool,
}

impl Default for EditorBehaviorState {
    /// Creates a new editor behavior state: snapping to the grid and the margins is on, so new
    /// objects line up by default, and everything else is off.
    fn default() -> Self {
        Self {
            snap_to_grid: true,
            snap_to_objects: false,
            snap_to_margins: true,
            show_grid_overlay: false,
            show_margins: true,
        }
    }
}

/// Identifies one resize handle around a selected page object.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ResizeHandle {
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
pub(crate) enum ObjectDragMode {
    Move,
    Resize(ResizeHandle),
}

/// Page-layout edit command type used by this local editor instance.
pub(crate) type PageEditorEdit = PageLayoutEdit;

/// Stores command callbacks for the currently rendered page editor.
#[derive(Clone)]
pub(crate) struct ActivePageEditor {
    report_id: u64,
    refresh: Rc<dyn Fn()>,
    /// The page's setup and its size in points, as the editor has them now.
    page_setup: Rc<dyn Fn() -> (PageSetupV1, (f64, f64))>,
    /// Changes the page's setup as one undoable edit.
    set_page_setup: Rc<dyn Fn(PageSetupV1, (f64, f64))>,
    /// What this editor displaced while it is the active one, so it can be handed back.
    displaced: Rc<RefCell<Option<DisplacedEditorTarget>>>,
    undo: Rc<dyn Fn() -> Option<(bool, bool, bool)>>,
    redo: Rc<dyn Fn() -> Option<(bool, bool, bool)>>,
    revision: Rc<dyn Fn() -> u64>,
    mark_saved: Rc<dyn Fn(u64) -> (bool, bool, bool)>,
    redraw: Rc<dyn Fn()>,
}

/// The editor and sidebar refresh that were the active ones before another editor took over.
type DisplacedEditorTarget = (Option<ActivePageEditor>, Option<Rc<dyn Fn()>>);

impl ActivePageEditor {
    /// Makes this editor the one that undo, redo and the sidebar refresh commands target, until
    /// [`Self::deactivate`]. A window of a template editor calls it when it gains focus, so the
    /// commands follow the window the user is working in.
    pub(crate) fn activate(&self) {
        if self.displaced.borrow().is_some() {
            return;
        }
        let previous = (
            ACTIVE_PAGE_EDITOR.with(|slot| slot.borrow().clone()),
            SIDEBAR_REFRESH.with(|slot| slot.borrow().clone()),
        );
        *self.displaced.borrow_mut() = Some(previous);
        ACTIVE_PAGE_EDITOR.with(|slot| slot.replace(Some(self.clone())));
        SIDEBAR_REFRESH.with(|slot| slot.replace(Some(self.refresh.clone())));
    }

    /// Hands the commands back to the editor this one displaced. Nothing is handed back when
    /// another editor has taken over since.
    pub(crate) fn deactivate(&self) {
        let Some((editor, refresh)) = self.displaced.borrow_mut().take() else {
            return;
        };
        let still_ours = ACTIVE_PAGE_EDITOR
            .with(|slot| slot.borrow().as_ref().is_some_and(|active| Rc::ptr_eq(&active.undo, &self.undo)));
        if still_ours {
            ACTIVE_PAGE_EDITOR.with(|slot| slot.replace(editor));
            SIDEBAR_REFRESH.with(|slot| slot.replace(refresh));
        }
    }

    /// The page's setup and its size in points.
    pub(crate) fn page_setup(&self) -> (PageSetupV1, (f64, f64)) {
        (self.page_setup)()
    }

    /// Changes the page's size, orientation, units or margins. It is one edit in the history, so
    /// it can be undone like any other.
    pub(crate) fn set_page_setup(&self, setup: PageSetupV1, size: (f64, f64)) {
        (self.set_page_setup)(setup, size);
    }

    /// Rebuilds the widget tree and inspector of this editor.
    pub(crate) fn refresh_sidebars(&self) {
        (self.refresh)();
    }

    /// Requests an undo and returns the updated history state.
    pub(crate) fn undo(&self) -> Option<(u64, bool, bool, bool)> {
        let (can_undo, can_redo, is_dirty) = (self.undo)()?;
        Some((self.report_id, can_undo, can_redo, is_dirty))
    }

    /// Requests a redo and returns the updated history state.
    pub(crate) fn redo(&self) -> Option<(u64, bool, bool, bool)> {
        let (can_undo, can_redo, is_dirty) = (self.redo)()?;
        Some((self.report_id, can_undo, can_redo, is_dirty))
    }

    /// Marks the current editor revision as saved and returns the updated state.
    pub(crate) fn mark_saved(&self) -> (u64, bool, bool, bool) {
        self.mark_saved_at(self.revision())
    }

    /// The revision the page is at, which says what a save that starts now holds.
    pub(crate) fn revision(&self) -> u64 {
        (self.revision)()
    }

    /// Marks an earlier revision as the saved one, and returns the updated state. Edits made since
    /// then are still to be saved.
    pub(crate) fn mark_saved_at(&self, revision: u64) -> (u64, bool, bool, bool) {
        let (can_undo, can_redo, is_dirty) = (self.mark_saved)(revision);
        (self.report_id, can_undo, can_redo, is_dirty)
    }

    /// Requests that the page editor canvas redraw itself.
    pub(crate) fn redraw(&self) {
        (self.redraw)();
    }
}

/// Builds the handle a window uses to drive one editor: undo, redo, saved mark and redraw. A
/// report's editor is also made the one that shell-level undo/redo commands target.
fn make_page_editor_handle(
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
    refresh_sidebars: Rc<dyn Fn()>,
    page_id: String,
) -> ActivePageEditor {
    let state_for_setup = state.clone();
    let history_for_setup = history.clone();
    let history_changed_for_setup = history_changed.clone();
    let objects_changed_for_setup = objects_changed.clone();
    let report_file_path_for_undo = report_file_path.clone();
    let report_file_path_for_redo = report_file_path.clone();
    let (refresh_for_undo, refresh_for_redo) = (refresh_sidebars.clone(), refresh_sidebars.clone());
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
            // An undone step may have added or removed widgets, which the widget list has to show.
            refresh_for_undo();
            let history = history_for_undo.borrow();
            return Some((history.can_undo(), history.can_redo(), history.is_dirty()));
        }
        None
    });

    let canvas_for_redo = canvas.clone();
    let history_for_mark_saved = history.clone();
    let objects_for_mark_saved = objects.clone();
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
            refresh_for_redo();
            let history = history.borrow();
            return Some((history.can_undo(), history.can_redo(), history.is_dirty()));
        }
        None
    });
    let refresh_for_mark_saved = refresh_sidebars.clone();
    let revision = {
        let history = history_for_mark_saved.clone();
        Rc::new(move || history.borrow().revision())
    };
    let mark_saved = Rc::new(move |revision: u64| {
        {
            let mut history = history_for_mark_saved.borrow_mut();
            history.mark_saved_at(revision);
        }
        // The widgets are saved in this version's format now, so the warnings about how they were
        // loaded (upgrade notes, and that they came from a newer version) no longer apply.
        let had_warnings = {
            let mut widgets = objects_for_mark_saved.borrow_mut();
            let had = widgets.iter().any(|object| object.load_info.has_warnings());
            for object in widgets.iter_mut() {
                object.load_info = crate::state::WidgetLoadInfoV1::default();
            }
            had
        };
        if had_warnings {
            refresh_for_mark_saved();
        }
        let history = history_for_mark_saved.borrow();
        (history.can_undo(), history.can_redo(), history.is_dirty())
    });
    let redraw = {
        let canvas = canvas.clone();
        Rc::new(move || {
            canvas.queue_draw();
        })
    };

    let page_setup = {
        let state = state_for_setup.clone();
        Rc::new(move || {
            let state = state.borrow();
            (state.page_setup.clone(), (state.page_width, state.page_height))
        })
    };
    let set_page_setup = {
        let (state, history, history_changed, objects_changed, canvas) = (
            state_for_setup,
            history_for_setup,
            history_changed_for_setup,
            objects_changed_for_setup,
            canvas.clone(),
        );
        Rc::new(move |setup: PageSetupV1, size: (f64, f64)| {
            let (before, before_size) = {
                let state = state.borrow();
                (state.page_setup.clone(), (state.page_width, state.page_height))
            };
            if before == setup && before_size == size {
                return;
            }
            state.borrow_mut().set_page_setup(setup.clone(), size);
            record_page_editor_edit(
                &history,
                &history_changed,
                PageEditorEdit::UpdatePageSetup {
                    page_id: page_id.clone(),
                    before,
                    before_size,
                    after: setup,
                    after_size: size,
                },
            );
            canvas.queue_draw();
            objects_changed();
        })
    };
    ActivePageEditor {
        report_id,
        refresh: refresh_sidebars,
        page_setup,
        set_page_setup,
        displaced: Rc::new(RefCell::new(None)),
        undo,
        redo,
        revision,
        mark_saved,
        redraw,
    }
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
            column_drop: None,
            column_ghost: None,
            selected_cells: None,
            line_axis_locks: HashMap::new(),
            last_select_all: None,
            last_viewport: None,
            query_result: None,
            page_set_name: String::new(),
            mode: EditorMode::Report,
            queries: available_queries(),
        }
    }

    /// Takes a new page setup and page size, and fits the page to the view again.
    fn set_page_setup(&mut self, setup: PageSetupV1, size: (f64, f64)) {
        self.page_setup = setup;
        self.page_width = size.0;
        self.page_height = size.1;
        self.fit_initialized = false;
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

    /// Zoom at which the whole page fits a viewport.
    fn fit_zoom_for(&self, viewport_width: f64, viewport_height: f64) -> f64 {
        let available_width = (viewport_width - FIT_MARGIN_PX).max(1.0);
        let available_height = (viewport_height - FIT_MARGIN_PX).max(1.0);
        (available_width / (self.page_width + PAGE_SHADOW_OFFSET_PX))
            .min(available_height / (self.page_height + PAGE_SHADOW_OFFSET_PX))
    }

    /// Keeps the page the same relative size when the viewport changes (resize, maximize, restore).
    ///
    /// The zoom scales with the fit zoom, and the page point at the viewport center stays there.
    fn follow_viewport_resize(&mut self, viewport_width: f64, viewport_height: f64) {
        let Some((old_width, old_height)) = self.last_viewport.replace((viewport_width, viewport_height)) else {
            return;
        };
        if !self.fit_initialized
            || (old_width - viewport_width).abs() < 1.0 && (old_height - viewport_height).abs() < 1.0
            || old_width <= 0.0
            || old_height <= 0.0
        {
            return;
        }
        let old_fit = self.fit_zoom_for(old_width, old_height);
        let new_fit = self.fit_zoom_for(viewport_width, viewport_height);
        if old_fit <= 0.0 {
            return;
        }
        let anchor_x = (old_width / 2.0 - self.pan_x) / self.zoom;
        let anchor_y = (old_height / 2.0 - self.pan_y) / self.zoom;
        self.zoom = (self.zoom * new_fit / old_fit).clamp(MIN_ZOOM, MAX_ZOOM);
        self.pan_x = viewport_width / 2.0 - anchor_x * self.zoom;
        self.pan_y = viewport_height / 2.0 - anchor_y * self.zoom;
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
    pub(crate) fn screen_to_page_index(&self, x: f64, y: f64) -> (usize, f64, f64) {
        let stride = (self.page_width + canvas::CONTINUATION_PAGE_GAP_PX) * self.zoom;
        let page_index = if stride > 0.0 {
            (((x - self.pan_x) / stride).floor().max(0.0)) as usize
        } else {
            0
        };
        let (page_x, page_y) = self.screen_to_page(x - stride * page_index as f64, y);
        (page_index, page_x, page_y)
    }

    /// Converts a screen point to page coordinates on the first page.
    pub(crate) fn screen_to_page(&self, x: f64, y: f64) -> (f64, f64) {
        ((x - self.pan_x) / self.zoom, (y - self.pan_y) / self.zoom)
    }
}

/// Rebuilds the widget tree and inspector for the current editor selection.
fn refresh_editor_sidebars(
    widget_tree_host: &gtk::Box,
    inspector_host: &gtk::Box,
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionState>>,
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
    query_result_column_names_by_query_id: HashMap<String, Vec<String>>,
    report_title: &str,
) {
    let (page_width, page_height) = {
        let state_snapshot = state.borrow();
        (state_snapshot.page_width, state_snapshot.page_height)
    };
    let page_setup = state.borrow().page_setup.clone();
    canvas_update_editor_canvas_extent(canvas, page_width, page_height, &objects.borrow());
    state.borrow_mut().selected_object_id = selection_state
        .borrow()
        .primary_widget_id()
        .map(ToString::to_string);
    // Remember which header cells or columns are selected so the canvas can draw their handles.
    let selected_cells = state.borrow().selected_object_id.clone().and_then(|object_id| {
        let mut cells = column_drag::SelectedCells { object_id: object_id.clone(), headers: Vec::new(), bodies: Vec::new() };
        for target in selection_state.borrow().selected_targets() {
            let SelectionTargetV1::SubComponent { widget_id, component_id } = target else {
                continue;
            };
            if *widget_id != object_id {
                continue;
            }
            match component_id.split_once(':') {
                Some(("header", index)) => cells.headers.extend(index.parse::<usize>().ok()),
                Some(("column", index)) => cells.bodies.extend(index.parse::<usize>().ok()),
                _ => {}
            }
        }
        (!cells.headers.is_empty() || !cells.bodies.is_empty()).then_some(cells)
    });
    state.borrow_mut().selected_cells = selected_cells;
    canvas.queue_draw();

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
        let query_result_column_names_by_query_id_for_refresh =
            query_result_column_names_by_query_id.clone();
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
                query_result_column_names_by_query_id_for_refresh.clone(),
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
        clear_box_children(widget_tree_host);
        widget_tree_host.append(&widget_tree::build_widget_tree_sidebar(
            report_title,
            &objects_snapshot,
            &query_result_column_names,
            &query_result_column_names_by_query_id,
            &state.borrow().queries.clone(),
            selection_state.clone(),
            expanded_widget_ids.clone(),
            {
                let objects = objects.clone();
                let objects_changed = objects_changed.clone();
                let selection_state = selection_state.clone();
                let area = canvas.clone();
                let page_id = page_id_for_widgets.clone();
                let page_setup = page_setup.clone();
                let refresh_again = refresh_again_for_add.clone();
                move |kind| {
                    if add_widget_to_page(
                        &objects,
                        &selection_state,
                        &objects_changed,
                        &area,
                        &page_id,
                        &page_setup,
                        page_width,
                        page_height,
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
            {
                let (host, selection_state) = (widget_tree_host.clone(), selection_state.clone());
                let refresh_again = refresh_again.clone();
                move |target: SelectionTargetV1, row: &gtk::Widget, x: f64, y: f64| {
                    // Work out where the menu goes before the list is rebuilt under the row.
                    let host_widget: &gtk::Widget = host.upcast_ref();
                    let Some(point) = row.compute_point(host_widget, &gtk::graphene::Point::new(x as f32, y as f32))
                    else {
                        return;
                    };
                    let selected = selection_state.borrow().selected_targets().iter().any(|t| *t == target);
                    if !selected {
                        selection_state.borrow_mut().replace(target.clone());
                        refresh_again();
                    }
                    context_menu::show_menu_for_list_row(
                        target.widget_id(),
                        host_widget,
                        f64::from(point.x()),
                        f64::from(point.y()),
                    );
                }
            },
        ));
    }

    inspector::show_selected_object_inspector(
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

/// Records one completed page edit and publishes the updated undo/redo state.
///
/// A run of similar edits to the same widget within a second of each other, such as clicking a
/// number field's arrow repeatedly, shares one undo step.
pub(crate) fn record_page_editor_edit(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    edit: PageEditorEdit,
) {
    history.borrow_mut().record_merging(
        edit,
        std::time::Instant::now(),
        crate::state::EDIT_MERGE_WINDOW,
        PageEditorEdit::merged_with,
    );
    notify_history_changed(history, history_changed);
}

/// Records the edits one action made as a single undo step.
pub(crate) fn record_page_editor_edits(
    history: &Rc<RefCell<EditHistory<PageEditorEdit>>>,
    history_changed: &Rc<dyn Fn(bool, bool, bool)>,
    edits: Vec<PageEditorEdit>,
) {
    if let Some(edit) = PageEditorEdit::batch(edits) {
        record_page_editor_edit(history, history_changed, edit);
    }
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
        } => crate::ui::workspace::page_layout::editor::widgets::text::set_text_frame_snapshot(
            objects,
            object_id,
            after.clone(),
        ),
        PageEditorEdit::UpdateCurrentDate {
            object_id, after, ..
        } => crate::ui::workspace::page_layout::editor::widgets::current_date::set_current_date_snapshot(
            objects,
            object_id,
            after.clone(),
        ),
        PageEditorEdit::UpdateChart {
            object_id, after, ..
        } => widgets::chart::set_chart_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateWatermark {
            object_id, after, ..
        } => set_watermark_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateLine {
            object_id, after, ..
        } => widgets::line::set_line_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateImageFrame {
            object_id, after, ..
        } => set_image_frame_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdateQueryTable {
            object_id, after, ..
        } => set_query_table_frame_snapshot(objects, object_id, after.clone()),
        PageEditorEdit::UpdatePageSetup { after, after_size, .. } => {
            state.borrow_mut().set_page_setup(after.clone(), *after_size);
        }
        PageEditorEdit::Batch(edits) => {
            for edit in edits {
                apply_page_editor_edit(objects, state, edit);
            }
        }
        PageEditorEdit::SetLocked { object_id, after, .. } => set_object_locked(objects, object_id, *after),
        PageEditorEdit::ReorderStack { changes, .. } => {
            for (object_id, _, after) in changes {
                set_object_z_index(objects, object_id, *after);
            }
        }
        PageEditorEdit::AddObject { object, index, .. } => {
            insert_object_at(objects, object.clone(), *index);
            state.borrow_mut().selected_object_id = Some(object.id.clone());
        }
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
        } => crate::ui::workspace::page_layout::editor::widgets::text::set_text_frame_snapshot(
            objects,
            object_id,
            before.clone(),
        ),
        PageEditorEdit::UpdateCurrentDate {
            object_id, before, ..
        } => crate::ui::workspace::page_layout::editor::widgets::current_date::set_current_date_snapshot(
            objects,
            object_id,
            before.clone(),
        ),
        PageEditorEdit::UpdateChart {
            object_id, before, ..
        } => widgets::chart::set_chart_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateWatermark {
            object_id, before, ..
        } => set_watermark_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateLine {
            object_id, before, ..
        } => widgets::line::set_line_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateImageFrame {
            object_id, before, ..
        } => set_image_frame_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::UpdateQueryTable {
            object_id, before, ..
        } => set_query_table_frame_snapshot(objects, object_id, before.clone()),
        PageEditorEdit::Batch(edits) => {
            // The last change is taken back first.
            for edit in edits.iter().rev() {
                undo_page_editor_edit(objects, state, edit);
            }
        }
        PageEditorEdit::UpdatePageSetup { before, before_size, .. } => {
            state.borrow_mut().set_page_setup(before.clone(), *before_size);
        }
        PageEditorEdit::SetLocked { object_id, before, .. } => set_object_locked(objects, object_id, *before),
        PageEditorEdit::ReorderStack { changes, .. } => {
            for (object_id, before, _) in changes {
                set_object_z_index(objects, object_id, *before);
            }
        }
        PageEditorEdit::AddObject { object, .. } => {
            // Taking the object away is not blocked by its lock, as the lock came after it was added.
            let mut objects = objects.borrow_mut();
            objects.retain(|existing| existing.id != object.id);
            let mut state = state.borrow_mut();
            if state.selected_object_id.as_deref() == Some(object.id.as_str()) {
                state.selected_object_id = None;
            }
        }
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
            let mut selection_state = SelectionState::new();
            selection_state.replace(SelectionTargetV1::Widget {
                widget_id: selected_object_id.to_string(),
            });
            let history_changed = history_changed.unwrap_or_else(|| Rc::new(|_, _, _| {}));
            inspector::show_selected_object_inspector(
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
    inspector::show_empty_inspector(inspector_host);
}

/// Removes one page object by ID while preserving the data needed to undo deletion.
///
/// A locked object is never removed.
fn remove_object_by_id(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
) -> Option<(usize, PageObjectV1)> {
    let mut objects = objects.borrow_mut();
    let index = objects.iter().position(|object| object.id == object_id)?;
    if objects[index].locked {
        return None;
    }
    Some((index, objects.remove(index)))
}

/// Locks or unlocks one page object.
pub(crate) fn set_object_locked(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, locked: bool) {
    if let Some(object) = objects.borrow_mut().iter_mut().find(|object| object.id == object_id) {
        object.locked = locked;
    }
}

/// Sets the stacking value of one page object.
pub(crate) fn set_object_z_index(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object_id: &str, z_index: i32) {
    if let Some(object) = objects.borrow_mut().iter_mut().find(|object| object.id == object_id) {
        object.z_index = z_index;
    }
}

/// Inserts an object at its original index, clamping when the object list has changed.
pub(crate) fn insert_object_at(objects: &Rc<RefCell<Vec<PageObjectV1>>>, object: PageObjectV1, index: usize) {
    let mut objects = objects.borrow_mut();
    let insert_index = index.min(objects.len());
    objects.insert(insert_index, object);
}

/// Appends a newly created page widget to the current page and refreshes the editor state.
fn add_widget_to_page(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionState>>,
    objects_changed: &Rc<dyn Fn()>,
    area: &gtk::DrawingArea,
    page_id: &str,
    page_setup: &PageSetupV1,
    page_width: f64,
    page_height: f64,
    kind: PageWidgetCreationKindV1,
) -> bool {
    let object = create_new_page_widget(
        objects.borrow().as_slice(),
        page_id,
        page_setup,
        page_width,
        page_height,
        kind,
    );
    objects.borrow_mut().push(object.clone());
    selection_state
        .borrow_mut()
        .replace(SelectionTargetV1::Widget {
            widget_id: object.id.clone(),
        });
    objects_changed();
    area.queue_draw();
    true
}

/// Moves the selected widget up or down in z order.
fn move_selected_widget_z_index(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    selection_state: &Rc<RefCell<SelectionState>>,
    objects_changed: &Rc<dyn Fn()>,
    area: &gtk::DrawingArea,
    delta: i32,
) -> bool {
    if !selection_state.borrow().is_single_selection() {
        return false;
    }
    let Some(widget_id) = selection_state
        .borrow()
        .primary_widget_id()
        .map(ToString::to_string)
    else {
        return false;
    };
    let mut objects = objects.borrow_mut();
    let Some(current_index) = objects.iter().position(|object| object.id == widget_id) else {
        return false;
    };
    // Where a locked widget sits in the stack is one of the things that cannot change.
    if objects[current_index].locked {
        return false;
    }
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
    page_setup: &PageSetupV1,
    page_width: f64,
    page_height: f64,
    kind: PageWidgetCreationKindV1,
) -> PageObjectV1 {
    let next_index = existing_objects
        .iter()
        .filter_map(|object| {
            object
                .id
                .rsplit_once('-')
                .and_then(|(_, suffix)| suffix.parse::<u64>().ok())
        })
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
        PageWidgetCreationKindV1::DatabaseName => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(72.0),
            LengthV1::points(240.0),
            LengthV1::points(24.0),
        ),
        PageWidgetCreationKindV1::ReportTitle => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(36.0),
            LengthV1::points((page_width - 72.0).max(72.0)),
            LengthV1::points(36.0),
        ),
        PageWidgetCreationKindV1::PageNumber => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points((page_height - 36.0 - 24.0).max(36.0)),
            LengthV1::points((page_width - 72.0).max(72.0)),
            LengthV1::points(24.0),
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
        PageWidgetCreationKindV1::Watermark => {
            watermark_bounds(page_setup, page_width, page_height)
        }
        PageWidgetCreationKindV1::QueryTable => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(540.0),
            LengthV1::points(360.0),
        ),
        PageWidgetCreationKindV1::Chart => RectV1::new(
            LengthV1::points(36.0),
            LengthV1::points(96.0),
            LengthV1::points(360.0),
            LengthV1::points(240.0),
        ),
    };
    let widget_kind = match kind {
        PageWidgetCreationKindV1::Text => {
            PageObjectKindV1::TextFrame(TextFrameObjectV1::literal(String::new()))
        }
        PageWidgetCreationKindV1::ReportTitle => PageObjectKindV1::TextFrame(TextFrameObjectV1::report_title_widget()),
        PageWidgetCreationKindV1::DatabaseName => PageObjectKindV1::TextFrame(TextFrameObjectV1::database_name_widget()),
        PageWidgetCreationKindV1::PageNumber => PageObjectKindV1::TextFrame(TextFrameObjectV1 {
            style: crate::state::TextStyleV1 {
                alignment: crate::state::TextAlignmentV1::Center,
                ..crate::state::TextStyleV1::default()
            },
            ..TextFrameObjectV1::page_number("Page ", "", crate::state::PageNumberFormatV1::PlainNumbers)
        }),
        PageWidgetCreationKindV1::CurrentDate => PageObjectKindV1::CurrentDate(
            CurrentDateObjectV1::new(Some(
                crate::formatting::moment::DEFAULT_CURRENT_DATE_PATTERN.to_string(),
            )),
        ),
        PageWidgetCreationKindV1::Line => PageObjectKindV1::Line(LineObjectV1::horizontal(
            bounds.y,
            bounds.x,
            LengthV1::points(bounds.x.value + bounds.width.value),
            StrokeV1::default(),
        )),
        PageWidgetCreationKindV1::Image => PageObjectKindV1::ImageFrame(ImageFrameObjectV1 {
            asset_id: None,
            source: ImageSourceV1::Embedded {
                attachment_hash: String::new(),
            },
            background_color: None,
            opacity_percent: 100,
            fit_mode: Default::default(),
            render: Default::default(),
        }),
        PageWidgetCreationKindV1::Watermark => {
            PageObjectKindV1::Watermark(WatermarkObjectV1::new())
        }
        PageWidgetCreationKindV1::Chart => PageObjectKindV1::Chart(crate::state::ChartObjectV1::default()),
        PageWidgetCreationKindV1::QueryTable => {
            PageObjectKindV1::QueryTable(QueryTableFrameObjectV1 {
                query_id: String::new(),
                table: QueryTableObjectV1::new(),
            })
        }
    };
    let mut object = PageObjectV1::new(object_id, page_id.to_string(), bounds, widget_kind);
    object.z_index = match kind {
        PageWidgetCreationKindV1::Watermark => {
            existing_objects
                .iter()
                .map(|object| object.z_index)
                .min()
                .unwrap_or(0)
                - 1
        }
        _ => {
            existing_objects
                .iter()
                .map(|object| object.z_index)
                .max()
                .unwrap_or(0)
                + 1
        }
    };
    object
}

/// Builds the default watermark bounds so the overlay covers the printable page area.
fn watermark_bounds(page_setup: &PageSetupV1, page_width: f64, page_height: f64) -> RectV1 {
    let left = length_to_points(page_setup.margins.left);
    let right = length_to_points(page_setup.margins.right);
    let top = length_to_points(page_setup.margins.top);
    let bottom = length_to_points(page_setup.margins.bottom);
    RectV1::new(
        LengthV1::points(left),
        LengthV1::points(top),
        LengthV1::points((page_width - left - right).max(1.0)),
        LengthV1::points((page_height - top - bottom).max(1.0)),
    )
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
pub(crate) fn set_object_frame(
    objects: &Rc<RefCell<Vec<PageObjectV1>>>,
    object_id: &str,
    frame: PageFrameV1,
) {
    let mut objects = objects.borrow_mut();
    if let Some(object) = objects.iter_mut().find(|object| object.id == object_id) {
        object.frame = frame;
    }
}

#[cfg(test)]
mod tests {
    /// Resizing the window scales the zoom so the page keeps its relative size and position.
    #[test]
    fn viewport_resize_scales_zoom_and_keeps_the_page_centered() {
        let mut state = EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0);
        state.fit_page_if_needed(1000.0, 900.0);
        state.follow_viewport_resize(1000.0, 900.0);
        let page_center = |state: &EditorViewportState, w: f64, h: f64| {
            ((w / 2.0 - state.pan_x) / state.zoom, (h / 2.0 - state.pan_y) / state.zoom)
        };
        let before = (state.zoom, page_center(&state, 1000.0, 900.0));
        state.follow_viewport_resize(500.0, 450.0);
        assert!(state.zoom < before.0 * 0.6, "zoom {} should shrink with the window", state.zoom);
        let after = page_center(&state, 500.0, 450.0);
        assert!((after.0 - before.1.0).abs() < 1e-6 && (after.1 - before.1.1).abs() < 1e-6);
        state.follow_viewport_resize(1000.0, 900.0);
        assert!((state.zoom - before.0).abs() < 1e-6, "restoring the size restores the zoom");
    }

    use super::PageWidgetCreationKindV1;
    use super::*;
    use crate::state::{LengthV1, PageObjectKindV1, PageSetupV1, PaperSizeV1, TextFrameObjectV1};
    use crate::state::{PageUnitSystemV1, WatermarkPresetV1};
    use crate::ui::workspace::page_layout::editor::canvas::{
        editor_grid_step_points, frame_origin_point, ordered_page_objects_for_draw,
    };
    use crate::ui::workspace::page_layout::editor::windows::image_source_wizard::{
        clamp_dimensions_to_source, estimate_embedded_png_bytes_from_dimensions,
        linked_image_selection_path, relative_path_from,
    };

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

    #[test]
    fn a_locked_widget_cannot_be_deleted_or_restacked_until_it_is_unlocked() {
        let objects = Rc::new(RefCell::new(vec![
            test_object("a", 1, point_rect(0.0, 0.0, 10.0, 10.0)),
            test_object("b", 2, point_rect(0.0, 0.0, 10.0, 10.0)),
        ]));
        set_object_locked(&objects, "a", true);
        assert!(remove_object_by_id(&objects, "a").is_none(), "a locked widget stays");
        assert_eq!(objects.borrow().len(), 2);
        assert!(remove_object_by_id(&objects, "b").is_some(), "other widgets are not affected");

        // Locking is an edit that undoes and redoes like any other.
        let state = Rc::new(RefCell::new(EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0)));
        let objects = Rc::new(RefCell::new(vec![test_object("c", 1, point_rect(0.0, 0.0, 10.0, 10.0))]));
        let edit = PageEditorEdit::SetLocked {
            page_id: "page-1".to_string(),
            object_id: "c".to_string(),
            before: false,
            after: true,
        };
        apply_page_editor_edit(&objects, &state, &edit);
        assert!(objects.borrow()[0].locked);
        undo_page_editor_edit(&objects, &state, &edit);
        assert!(!objects.borrow()[0].locked);
        assert!(remove_object_by_id(&objects, "c").is_some(), "an unlocked widget can be deleted again");
    }

    #[test]
    fn deleting_several_widgets_undoes_and_redoes_as_one_step() {
        let state = Rc::new(RefCell::new(EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0)));
        let objects = Rc::new(RefCell::new(vec![
            test_object("a", 1, point_rect(0.0, 0.0, 10.0, 10.0)),
            test_object("b", 2, point_rect(0.0, 0.0, 10.0, 10.0)),
            test_object("c", 3, point_rect(0.0, 0.0, 10.0, 10.0)),
        ]));
        let mut history = EditHistory::new(300);
        let mut deletions = Vec::new();
        for id in ["a", "b", "c"] {
            let (index, object) = remove_object_by_id(&objects, id).unwrap();
            deletions.push(PageEditorEdit::DeleteObject { page_id: object.page_id.clone(), object, index });
        }
        history.record(PageEditorEdit::batch(deletions).unwrap());
        assert!(objects.borrow().is_empty());

        assert!(history.undo_with(|edit| undo_page_editor_edit(&objects, &state, edit)));
        let ids: Vec<String> = objects.borrow().iter().map(|object| object.id.clone()).collect();
        assert_eq!(ids, vec!["a", "b", "c"], "one undo brings all three back in their old order");
        assert!(!history.can_undo());

        assert!(history.redo_with(|edit| apply_page_editor_edit(&objects, &state, edit)));
        assert!(objects.borrow().is_empty(), "one redo removes all three again");
    }

    #[test]
    fn moving_in_the_stack_and_adding_a_widget_undo_and_redo() {
        let state = Rc::new(RefCell::new(EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0)));
        let objects = Rc::new(RefCell::new(vec![
            test_object("a", 0, point_rect(0.0, 0.0, 10.0, 10.0)),
            test_object("b", 1, point_rect(0.0, 0.0, 10.0, 10.0)),
        ]));
        let z = |objects: &Rc<RefCell<Vec<PageObjectV1>>>, id: &str| {
            objects.borrow().iter().find(|object| object.id == id).unwrap().z_index
        };

        // Sending "b" to the back swaps the two.
        let reorder = PageEditorEdit::ReorderStack {
            page_id: "page-1".to_string(),
            changes: vec![("a".to_string(), 0, 1), ("b".to_string(), 1, 0)],
        };
        apply_page_editor_edit(&objects, &state, &reorder);
        assert_eq!((z(&objects, "a"), z(&objects, "b")), (1, 0));
        undo_page_editor_edit(&objects, &state, &reorder);
        assert_eq!((z(&objects, "a"), z(&objects, "b")), (0, 1));

        // A duplicate is added with an edit, and taking it back removes it, even once locked.
        let copy = super::context_menu::duplicate_of(&objects.borrow(), "a").unwrap();
        let add = PageEditorEdit::AddObject { page_id: "page-1".to_string(), object: copy.clone(), index: 2 };
        apply_page_editor_edit(&objects, &state, &add);
        assert_eq!(objects.borrow().len(), 3);
        assert_eq!(state.borrow().selected_object_id.as_deref(), Some(copy.id.as_str()));
        set_object_locked(&objects, &copy.id, true);
        undo_page_editor_edit(&objects, &state, &add);
        assert_eq!(objects.borrow().len(), 2);
        assert_eq!(state.borrow().selected_object_id, None);
    }

    #[test]
    fn repeated_changes_to_one_widget_merge_but_changes_to_two_widgets_do_not() {
        let frame = |x: f64| test_object("a", 1, point_rect(x, 0.0, 10.0, 10.0)).frame;
        let update = |id: &str, from: f64, to: f64| PageEditorEdit::UpdateObjectFrame {
            page_id: "page-1".to_string(),
            object_id: id.to_string(),
            before: frame(from),
            after: frame(to),
        };
        let merged = update("a", 1.0, 2.0).merged_with(&update("a", 2.0, 3.0)).unwrap();
        assert_eq!(merged, update("a", 1.0, 3.0), "it runs from the first before to the last after");
        assert!(update("a", 1.0, 2.0).merged_with(&update("b", 2.0, 3.0)).is_none());
        let delete = PageEditorEdit::DeleteObject {
            page_id: "page-1".to_string(),
            object: test_object("a", 1, point_rect(0.0, 0.0, 1.0, 1.0)),
            index: 0,
        };
        assert!(delete.merged_with(&delete.clone()).is_none(), "deletions never merge");
        // The same group nudged twice is still one step.
        let group = |from, to| PageEditorEdit::batch(vec![update("a", from, to), update("b", from, to)]).unwrap();
        assert_eq!(group(1.0, 2.0).merged_with(&group(2.0, 5.0)), Some(group(1.0, 5.0)));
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
            unit_system: PageUnitSystemV1::Metric,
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

    /// Confirms a new editor snaps to the grid and the margins, and to nothing else.
    #[test]
    fn editor_behavior_snaps_to_grid_and_margins_by_default() {
        let behavior = EditorBehaviorState::default();
        assert!(behavior.snap_to_grid);
        assert!(behavior.snap_to_margins);
        assert!(!behavior.snap_to_objects);
        assert!(!behavior.show_grid_overlay);
        assert!(behavior.show_margins);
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
            snap_to_margins: false,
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
        let frame = PageFrameV1::from_top_left_rect_with_origin(
            rect_from_points(&snapped),
            FrameOriginV1::Center,
        );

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
            ordered
                .iter()
                .map(|object| object.id.as_str())
                .collect::<Vec<_>>(),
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
            &PageSetupV1::default(),
            612.0,
            792.0,
            PageWidgetCreationKindV1::CurrentDate,
        );

        assert!(matches!(object.kind, PageObjectKindV1::CurrentDate(_)));
        let PageObjectKindV1::CurrentDate(current_date) = object.kind else {
            panic!("The add-widget popup should create a current-date object.");
        };
        assert_eq!(
            current_date.format.as_deref(),
            Some("YYYY-MM-DD HH:mm"),
            "Current-date widgets should use the same default format as the existing page shell."
        );
    }

    /// Confirms the add-widget popup can build a chart, which starts as a line chart with no data chosen.
    #[test]
    fn widget_tree_add_popup_creates_a_chart_widget() {
        let object = create_new_page_widget(&[], "page-1", &PageSetupV1::default(), 612.0, 792.0, PageWidgetCreationKindV1::Chart);
        let PageObjectKindV1::Chart(chart) = &object.kind else { panic!("a chart is created") };
        assert!(chart.chart_type.is_none(), "no chart type is chosen yet");
        assert!(chart.is_unbound());
        let rect = object.top_left_rect();
        assert!(length_to_points(rect.width) > 100.0 && length_to_points(rect.height) > 100.0, "it starts big enough to read");
        assert!(PageWidgetCreationKindV1::all().contains(&PageWidgetCreationKindV1::Chart));
    }

    /// Changing a chart can be undone and redone.
    #[test]
    fn a_chart_change_can_be_undone_and_redone() {
        use std::cell::RefCell;
        use std::rc::Rc;
        let object = create_new_page_widget(&[], "page-1", &PageSetupV1::default(), 612.0, 792.0, PageWidgetCreationKindV1::Chart);
        let id = object.id.clone();
        let objects = Rc::new(RefCell::new(vec![object]));
        let history = Rc::new(RefCell::new(EditHistory::new(DEFAULT_EDIT_HISTORY_LIMIT)));
        let history_changed: Rc<dyn Fn(bool, bool, bool)> = Rc::new(|_, _, _| {});
        let objects_changed: Rc<dyn Fn()> = Rc::new(|| {});
        widgets::chart::update_chart_object(&objects, &history, &history_changed, &objects_changed, &id, |chart| {
            chart.style.insert("series.smooth".to_string(), serde_json::json!(true));
        });
        let smooth = |objects: &Rc<RefCell<Vec<PageObjectV1>>>| match &objects.borrow()[0].kind {
            PageObjectKindV1::Chart(chart) => chart.style.contains_key("series.smooth"),
            _ => panic!("still a chart"),
        };
        assert!(smooth(&objects));
        let state = Rc::new(RefCell::new(EditorViewportState::new(PageSetupV1::default(), 612.0, 792.0)));
        assert!(history.borrow_mut().undo_with(|edit| undo_page_editor_edit(&objects, &state, edit)));
        assert!(!smooth(&objects));
        assert!(history.borrow_mut().redo_with(|edit| apply_page_editor_edit(&objects, &state, edit)));
        assert!(smooth(&objects));
    }

    /// Confirms the add-widget popup can build a watermark widget with the confidential preset.
    #[test]
    fn widget_tree_add_popup_creates_watermark_widget_with_default_overlay() {
        /*
         * The popup should create a usable watermark widget so the editor does
         * not need a follow-up conversion step.
         */
        let setup = PageSetupV1::default();
        let object = create_new_page_widget(
            &[],
            "page-1",
            &setup,
            612.0,
            792.0,
            PageWidgetCreationKindV1::Watermark,
        );

        assert!(matches!(object.kind, PageObjectKindV1::Watermark(_)));
        let rect = object.top_left_rect();
        let PageObjectKindV1::Watermark(watermark) = &object.kind else {
            panic!("The add-widget popup should create a watermark object.");
        };
        assert_eq!(
            watermark.preset,
            WatermarkPresetV1::Confidential,
            "Watermark widgets should default to the common confidential preset."
        );
        assert_eq!(
            watermark.style.font_size,
            LengthV1::points(30.0),
            "Watermark widgets should start with the larger overlay font size."
        );
        assert_eq!(
            watermark.style.color, crate::state::DEFAULT_WATERMARK_COLOR,
            "Watermark widgets should start with a faint overlay color."
        );
        let left = length_to_points(setup.margins.left);
        let right = length_to_points(setup.margins.right);
        let top = length_to_points(setup.margins.top);
        let bottom = length_to_points(setup.margins.bottom);
        assert_eq!(length_to_points(rect.x), left);
        assert_eq!(length_to_points(rect.y), top);
        assert_eq!(
            length_to_points(rect.width),
            (612.0 - left - right).max(1.0)
        );
        assert_eq!(
            length_to_points(rect.height),
            (792.0 - top - bottom).max(1.0)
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
    #[cfg(unix)]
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
                crate::state::ImageLinkPathKindV1::Relative
            ).expect("the unsaved selection is stored as an absolute path"),
            crate::state::ImageLinkPathV1::Absolute {
                root: crate::state::ImagePathRootV1::Posix,
                components: vec!["home".into(), "user".into(), "images".into(), "photo.png".into()],
            },
            "Without a saved report path, the helper should keep the absolute path."
        );
    }
}
