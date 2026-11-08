//! Page-set viewer: a zoomable 2D grid of rendered pages with a minimap.
//!
//! One page is centered with slivers of its neighbors visible. The user can
//! scroll smoothly, jump page to page with the arrow keys, zoom, and click the
//! minimap to move around the grid.

use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::state::PageLayoutV1;
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::cairo_draw::{
    PageBitmapV1, render_page_bitmap,
};
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns;
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, derive_page_render_plan};

/// Space around the page grid; the part beyond the gap shows neighboring pages.
const GRID_MARGIN_PX: f64 = 72.0;
/// Space between neighboring pages.
const PAGE_GAP_PX: f64 = 28.0;
const MIN_ZOOM: f64 = 0.1;
const MAX_ZOOM: f64 = 4.0;
const ZOOM_STEP: f64 = 1.2;
const MINIMAP_MAX_WIDTH_PX: f64 = 190.0;
const MINIMAP_MAX_HEIGHT_PX: f64 = 320.0;
/// Smallest minimap cell width at which page thumbnails are rendered.
const MINIMAP_THUMBNAIL_MIN_PX: f64 = 22.0;

/// View options shared with the View menu.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewerOptions {
    /// Show one page at a time instead of continuous scrolling.
    pub(crate) single: bool,
    /// Show the page minimap.
    pub(crate) minimap: bool,
}

thread_local! {
    static OPTIONS: Cell<ViewerOptions> = const { Cell::new(ViewerOptions { single: false, minimap: true }) };
    static APPLY_OPTIONS: RefCell<Option<Rc<dyn Fn(ViewerOptions)>>> = const { RefCell::new(None) };
}

/// Returns the current viewer options.
pub(crate) fn view_options() -> ViewerOptions {
    OPTIONS.with(Cell::get)
}

/// Updates the viewer options and applies them to the open viewer, if any.
pub(crate) fn set_view_options(change: impl FnOnce(&mut ViewerOptions)) {
    let mut options = view_options();
    change(&mut options);
    OPTIONS.with(|cell| cell.set(options));
    let apply = APPLY_OPTIONS.with(|slot| slot.borrow().clone());
    if let Some(apply) = apply {
        apply(options);
    }
}

/// Callbacks and data the viewer needs from its host.
pub(crate) struct GridViewerConfig {
    pub(crate) page_sets: Rc<RefCell<Vec<PageSetSummary>>>,
    pub(crate) report_title: String,
    pub(crate) initial_page_set_id: Option<String>,
    /// Opens the editor for the page set at the given index.
    pub(crate) on_edit: Rc<dyn Fn(usize)>,
    /// Returns to the list of all page sets.
    pub(crate) on_show_list: Rc<dyn Fn()>,
    /// Called whenever the visible page set changes.
    pub(crate) on_page_set_changed: Rc<dyn Fn(String)>,
}

/// One page's place in the grid.
#[derive(Clone, Copy, Debug)]
struct GridCell {
    row: usize,
    col: usize,
    page_index: usize,
}

/// Rendered state for the active page set.
struct ActivePageSet {
    plan: Rc<PageRenderPlanV1>,
    cells: Vec<GridCell>,
    rows: usize,
    cols: usize,
    page_width: f64,
    page_height: f64,
}

/// Mutable viewer state shared by the widgets.
struct ViewerState {
    active_index: usize,
    active: Option<ActivePageSet>,
    zoom: f64,
    focused: (usize, usize),
    cache: HashMap<(usize, u32), cairo::ImageSurface>,
    pending: Vec<(usize, u32)>,
    render_scheduled: bool,
    generation: u64,
    animation: Option<glib::SourceId>,
    fitted: bool,
    /// Set once the user zooms, so resizes stop re-fitting the page.
    user_zoomed: bool,
    /// Show one page at a time, zoomed to fit.
    single: bool,
    /// Pages drawn by the last canvas paint; these are kept when the cache is trimmed.
    visible: HashSet<usize>,
}

/// Returns the column label (A, B, ... Z, then numbers).
fn column_label(col: usize) -> String {
    if col < 26 {
        char::from(b'A' + col as u8).to_string()
    } else {
        (col + 1).to_string()
    }
}

/// Builds the render plan and grid layout for one page set.
fn build_active(page_set: &PageSetSummary, report_title: &str) -> Option<ActivePageSet> {
    let layout = PageLayoutV1 {
        page_setup: page_set.setup.clone(),
        page_definitions: vec![page_set.page.clone()],
        objects: page_set.objects.clone(),
        ..PageLayoutV1::default()
    };
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    let plan = derive_page_render_plan(
        report_title,
        std::slice::from_ref(&page_set.query_name),
        &layout,
        &assets,
        &attachments,
        page_set.report_file_path.as_deref(),
        &[page_set.query_result.as_ref()],
    )
    .ok()?;

    // The table's horizontal page count is the grid width; rows follow in reading order.
    let cols = plan
        .pages
        .first()
        .and_then(|page| {
            page.widgets.iter().find_map(|widget| match &widget.source {
                crate::state::PageObjectKindV1::QueryTable(table) => Some(
                    paginate_query_table_columns(
                        &table.table.columns,
                        crate::state::length_to_points(widget.bounds.width),
                    )
                    .len()
                    .max(1),
                ),
                _ => None,
            })
        })
        .unwrap_or(1);
    let cells: Vec<GridCell> = plan
        .pages
        .iter()
        .enumerate()
        .map(|(index, _)| GridCell {
            row: index / cols,
            col: index % cols,
            page_index: index,
        })
        .collect();
    let rows = cells.iter().map(|cell| cell.row).max().map_or(0, |r| r + 1);
    let cols = cols.min(cells.len().max(1));
    let (page_width, page_height) = plan
        .pages
        .first()
        .map(|page| page_size_points(&page.page_setup))
        .unwrap_or((612.0, 792.0));
    Some(ActivePageSet {
        plan: Rc::new(plan),
        cells,
        rows,
        cols,
        page_width,
        page_height,
    })
}

/// Widgets and state shared by every closure in the viewer.
struct Viewer {
    state: RefCell<ViewerState>,
    config: GridViewerConfig,
    scroller: gtk::ScrolledWindow,
    canvas: gtk::DrawingArea,
    minimap: gtk::DrawingArea,
    zoom_label: gtk::Label,
    zoom_in_button: gtk::Button,
    zoom_out_button: gtk::Button,
    status_label: gtk::Label,
    selector: gtk::DropDown,
    suppress_scroll_sync: Cell<bool>,
}

impl Viewer {
    /// Returns the space before the first and after the last page, sized so any page can be centered.
    fn margin(&self) -> (f64, f64) {
        let state = self.state.borrow();
        let Some(active) = &state.active else {
            return (GRID_MARGIN_PX, GRID_MARGIN_PX);
        };
        let width = f64::from(self.scroller.width());
        let height = f64::from(self.scroller.height());
        let width = if width > 1.0 { width } else { 800.0 };
        let height = if height > 1.0 { height } else { 600.0 };
        (
            ((width - active.page_width * state.zoom) / 2.0).max(GRID_MARGIN_PX),
            ((height - active.page_height * state.zoom) / 2.0).max(GRID_MARGIN_PX),
        )
    }

    /// Returns the grid content size at the current zoom.
    fn content_size(&self) -> (f64, f64) {
        let (mx, my) = self.margin();
        let state = self.state.borrow();
        let Some(active) = &state.active else {
            return (0.0, 0.0);
        };
        let pw = active.page_width * state.zoom;
        let ph = active.page_height * state.zoom;
        (
            mx * 2.0 + active.cols as f64 * pw + (active.cols.max(1) - 1) as f64 * PAGE_GAP_PX,
            my * 2.0 + active.rows as f64 * ph + (active.rows.max(1) - 1) as f64 * PAGE_GAP_PX,
        )
    }

    /// Returns the top-left of a grid cell in canvas coordinates.
    fn cell_origin(&self, row: usize, col: usize) -> (f64, f64) {
        let (mx, my) = self.margin();
        let state = self.state.borrow();
        let Some(active) = &state.active else {
            return (0.0, 0.0);
        };
        let pw = active.page_width * state.zoom;
        let ph = active.page_height * state.zoom;
        (
            mx + col as f64 * (pw + PAGE_GAP_PX),
            my + row as f64 * (ph + PAGE_GAP_PX),
        )
    }

    /// Resizes the canvas for the current zoom and grid.
    fn update_canvas_size(&self) {
        let (width, height) = if self.state.borrow().single {
            (1.0, 1.0)
        } else {
            self.content_size()
        };
        self.canvas.set_content_width(width.ceil() as i32);
        self.canvas.set_content_height(height.ceil() as i32);
        if let Some(active) = &self.state.borrow().active {
            let (_, _, _, total_w, total_h) = minimap_geometry(active);
            self.minimap.set_content_width(total_w.ceil() as i32 + 16);
            self.minimap.set_content_height(total_h.ceil() as i32 + 16);
        }
        self.canvas.queue_draw();
        self.minimap.queue_draw();
        self.zoom_label
            .set_text(&format!("{:.0}%", self.state.borrow().zoom * 100.0));
    }

    /// Updates the status text for the focused page.
    fn update_status(&self) {
        let state = self.state.borrow();
        let Some(active) = &state.active else {
            self.status_label.set_text("");
            return;
        };
        let (row, col) = state.focused;
        let number = active
            .cells
            .iter()
            .position(|cell| cell.row == row && cell.col == col)
            .map_or(1, |index| index + 1);
        self.status_label.set_text(&format!(
            "Page {number} of {}   ·   row {}, column {}",
            active.cells.len(),
            row + 1,
            column_label(col)
        ));
    }

    /// Queues a render of one page at a quantized pixel width.
    fn request_render(self: &Rc<Self>, page_index: usize, width_px: u32, front: bool) {
        {
            let mut state = self.state.borrow_mut();
            if state.cache.contains_key(&(page_index, width_px))
                || state.pending.contains(&(page_index, width_px))
            {
                return;
            }
            if front {
                state.pending.insert(0, (page_index, width_px));
            } else {
                state.pending.push((page_index, width_px));
            }
            if state.render_scheduled {
                return;
            }
            state.render_scheduled = true;
        }
        let viewer = self.clone();
        glib::idle_add_local_once(move || viewer.render_next());
    }

    /// Renders one queued page, then schedules the next one.
    fn render_next(self: &Rc<Self>) {
        let job = {
            let mut state = self.state.borrow_mut();
            if state.pending.is_empty() {
                state.render_scheduled = false;
                return;
            }
            let job = state.pending.remove(0);
            let plan = state.active.as_ref().map(|active| active.plan.clone());
            let generation = state.generation;
            (job, plan, generation)
        };
        let ((page_index, width_px), plan, generation) = job;
        if let Some(plan) = plan
            && let Ok(bitmap) = render_page_bitmap(&plan, page_index, f64::from(width_px))
            && let Some(surface) = bitmap_surface(bitmap)
        {
            let mut state = self.state.borrow_mut();
            if state.generation == generation {
                // Keep the cache bounded so very long reports do not exhaust memory.
                if state.cache.len() > 200 {
                    let visible = state.visible.clone();
                    state.cache.retain(|(index, _), _| visible.contains(index));
                    if state.cache.len() > 200 {
                        state.cache.clear();
                    }
                }
                state.cache.insert((page_index, width_px), surface);
            }
        }
        self.canvas.queue_draw();
        self.minimap.queue_draw();
        let viewer = self.clone();
        glib::idle_add_local_once(move || viewer.render_next());
    }

    /// Scrolls so the given cell is centered, optionally animated.
    fn scroll_to_cell(self: &Rc<Self>, row: usize, col: usize, animate: bool) {
        let (x, y) = self.cell_origin(row, col);
        let (pw, ph) = {
            let state = self.state.borrow();
            let Some(active) = &state.active else { return };
            (active.page_width * state.zoom, active.page_height * state.zoom)
        };
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        let target_x = (x + pw / 2.0 - h.page_size() / 2.0).clamp(0.0, (h.upper() - h.page_size()).max(0.0));
        let target_y = (y + ph / 2.0 - v.page_size() / 2.0).clamp(0.0, (v.upper() - v.page_size()).max(0.0));
        self.animate_to(target_x, target_y, animate);
    }

    /// Moves both scroll positions to a target, easing when animated.
    fn animate_to(self: &Rc<Self>, target_x: f64, target_y: f64, animate: bool) {
        if let Some(source) = self.state.borrow_mut().animation.take() {
            source.remove();
        }
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        if !animate {
            h.set_value(target_x);
            v.set_value(target_y);
            return;
        }
        let (start_x, start_y) = (h.value(), v.value());
        let steps = 14u32;
        let step = Rc::new(Cell::new(0u32));
        let viewer = self.clone();
        let source = glib::timeout_add_local(Duration::from_millis(16), move || {
            let n = step.get() + 1;
            step.set(n);
            let t = f64::from(n) / f64::from(steps);
            let eased = 1.0 - (1.0 - t).powi(3);
            h.set_value(start_x + (target_x - start_x) * eased);
            v.set_value(start_y + (target_y - start_y) * eased);
            if n >= steps {
                viewer.state.borrow_mut().animation = None;
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
        self.state.borrow_mut().animation = Some(source);
    }

    /// Updates the focused page to the one nearest the viewport center.
    fn sync_focus_from_scroll(&self) {
        if self.suppress_scroll_sync.get() || self.state.borrow().single {
            return;
        }
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        let center_x = h.value() + h.page_size() / 2.0;
        let center_y = v.value() + v.page_size() / 2.0;
        let (mx, my) = self.margin();
        let focused = {
            let state = self.state.borrow();
            let Some(active) = &state.active else { return };
            let pw = active.page_width * state.zoom + PAGE_GAP_PX;
            let ph = active.page_height * state.zoom + PAGE_GAP_PX;
            let col = (((center_x - mx + PAGE_GAP_PX / 2.0) / pw).floor().max(0.0) as usize)
                .min(active.cols.saturating_sub(1));
            let row = (((center_y - my + PAGE_GAP_PX / 2.0) / ph).floor().max(0.0) as usize)
                .min(active.rows.saturating_sub(1));
            (row, col)
        };
        if self.state.borrow().focused != focused {
            self.state.borrow_mut().focused = focused;
            self.update_status();
            self.canvas.queue_draw();
        }
        self.minimap.queue_draw();
    }

    /// Changes zoom while keeping the viewport center fixed.
    fn set_zoom(self: &Rc<Self>, zoom: f64) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        let old_zoom = self.state.borrow().zoom;
        if (zoom - old_zoom).abs() < 1e-6 {
            return;
        }
        self.state.borrow_mut().user_zoomed = true;
        let ratio = zoom / old_zoom;
        let (old_mx, old_my) = self.margin();
        let grid_x = (h.value() + h.page_size() / 2.0 - old_mx) * ratio;
        let grid_y = (v.value() + v.page_size() / 2.0 - old_my) * ratio;
        self.state.borrow_mut().zoom = zoom;
        let (new_mx, new_my) = self.margin();
        let (center_x, center_y) = (grid_x + new_mx, grid_y + new_my);
        self.suppress_scroll_sync.set(true);
        self.update_canvas_size();
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            let h = viewer.scroller.hadjustment();
            let v = viewer.scroller.vadjustment();
            h.set_value((center_x - h.page_size() / 2.0).max(0.0));
            v.set_value((center_y - v.page_size() / 2.0).max(0.0));
            viewer.suppress_scroll_sync.set(false);
            viewer.sync_focus_from_scroll();
        });
    }

    /// Chooses the zoom at which one page fits with neighbor slivers showing.
    fn fit_zoom(&self) -> f64 {
        let state = self.state.borrow();
        let Some(active) = &state.active else { return 1.0 };
        if state.single {
            let width = f64::from(self.canvas.width()).max(200.0) - 24.0;
            let height = f64::from(self.canvas.height()).max(200.0) - 24.0;
            return (width / active.page_width)
                .min(height / active.page_height)
                .clamp(MIN_ZOOM, 4.0);
        }
        // Leave room for a sliver of the neighbors on every side.
        let width = f64::from(self.scroller.width()).max(400.0) - (PAGE_GAP_PX + 40.0) * 2.0;
        let height = f64::from(self.scroller.height()).max(300.0) - (PAGE_GAP_PX + 24.0) * 2.0;
        (width / active.page_width)
            .min(height / active.page_height)
            .clamp(MIN_ZOOM, 1.5)
    }

    /// Re-fits the focused page to the viewport and centers it.
    fn refit(self: &Rc<Self>) {
        let zoom = self.fit_zoom();
        {
            let mut state = self.state.borrow_mut();
            state.zoom = zoom;
            state.user_zoomed = false;
        }
        self.update_canvas_size();
        let focused = self.state.borrow().focused;
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            if !viewer.state.borrow().single {
                viewer.scroll_to_cell(focused.0, focused.1, false);
            }
            viewer.canvas.queue_draw();
        });
    }

    /// Turns one-page-at-a-time mode on or off.
    fn set_single(self: &Rc<Self>, single: bool) {
        self.state.borrow_mut().single = single;
        self.zoom_in_button.set_sensitive(!single);
        self.zoom_out_button.set_sensitive(!single);
        self.update_canvas_size();
        self.refit();
    }

    /// Switches the viewer to another page set.
    fn show_page_set(self: &Rc<Self>, index: usize) {
        let page_set = self.config.page_sets.borrow().get(index).cloned();
        let Some(page_set) = page_set else { return };
        let active = build_active(&page_set, &self.config.report_title);
        {
            let mut state = self.state.borrow_mut();
            state.active_index = index;
            state.active = active;
            state.cache.clear();
            state.pending.clear();
            state.generation += 1;
            state.focused = (0, 0);
            state.fitted = false;
            state.user_zoomed = false;
        }
        (self.config.on_page_set_changed)(page_set.page_id.clone());
        self.refresh_pills();
        let zoom = self.fit_zoom();
        self.state.borrow_mut().zoom = zoom;
        self.update_canvas_size();
        self.update_status();
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            viewer.state.borrow_mut().focused = (0, 0);
            viewer.refit();
            viewer.update_status();
        });
    }

    /// Rebuilds the page-set drop-down.
    fn refresh_pills(self: &Rc<Self>) {
        let active_index = self.state.borrow().active_index;
        let labels: Vec<String> = self
            .config
            .page_sets
            .borrow()
            .iter()
            .map(|page_set| {
                format!(
                    "{}  ·  {} {}",
                    page_set.name,
                    page_set.page_count,
                    if page_set.page_count == 1 { "page" } else { "pages" }
                )
            })
            .collect();
        let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
        self.selector.set_model(Some(&gtk::StringList::new(&refs)));
        self.selector.set_selected(active_index as u32);
    }
}

/// Wraps a rendered bitmap in a surface scaled to its logical size.
fn bitmap_surface(bitmap: PageBitmapV1) -> Option<cairo::ImageSurface> {
    cairo::ImageSurface::create_for_data(
        bitmap.pixels,
        cairo::Format::ARgb32,
        bitmap.width,
        bitmap.height,
        bitmap.stride as i32,
    )
    .ok()
}

/// Paints one page from the cache, falling back to any cached size, then to a blank sheet.
fn paint_page(viewer: &Rc<Viewer>, cr: &cairo::Context, page_index: usize, width_px: u32, rect: (f64, f64, f64, f64), front: bool) {
    let (x, y, pw, ph) = rect;
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.16);
    cr.rectangle(x + 3.0, y + 3.0, pw, ph);
    let _ = cr.fill();
    let surface = {
        let state = viewer.state.borrow();
        state.cache.get(&(page_index, width_px)).cloned().or_else(|| {
            state
                .cache
                .iter()
                .find(|((index, _), _)| *index == page_index)
                .map(|(_, surface)| surface.clone())
        })
    };
    let exact = viewer.state.borrow().cache.contains_key(&(page_index, width_px));
    match surface {
        Some(surface) => {
            let _ = cr.save();
            cr.translate(x, y);
            let drawn_scale = pw / f64::from(surface.width());
            cr.scale(drawn_scale, drawn_scale);
            let pattern = cairo::SurfacePattern::create(&surface);
            pattern.set_filter(cairo::Filter::Good);
            let _ = cr.set_source(&pattern);
            let _ = cr.paint();
            let _ = cr.restore();
        }
        None => {
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.rectangle(x, y, pw, ph);
            let _ = cr.fill();
        }
    }
    if !exact {
        viewer.request_render(page_index, width_px, front);
    }
}

/// Draws the page grid for the visible region.
fn draw_canvas(viewer: &Rc<Viewer>, cr: &cairo::Context) {
    cr.set_source_rgb(0.90, 0.90, 0.92);
    let _ = cr.paint();
    let scale = f64::from(viewer.canvas.scale_factor().max(1));
    let single = viewer.state.borrow().single;
    if single {
        let zoom = viewer.fit_zoom();
        let (focused, page_index, page_width, page_height) = {
            let mut state = viewer.state.borrow_mut();
            state.zoom = zoom;
            let Some(active) = &state.active else { return };
            let focused = state.focused;
            let index = (focused.0 * active.cols + focused.1).min(active.cells.len().saturating_sub(1));
            let size = (active.page_width, active.page_height);
            (focused, index, size.0, size.1)
        };
        let _ = focused;
        let (pw, ph) = (page_width * zoom, page_height * zoom);
        let x = ((f64::from(viewer.canvas.width()) - pw) / 2.0).floor();
        let y = ((f64::from(viewer.canvas.height()) - ph) / 2.0).floor();
        let width_px = (((pw * scale) / 8.0).ceil() * 8.0).max(8.0) as u32;
        {
            let mut state = viewer.state.borrow_mut();
            state.pending.retain(|(_, w)| *w != width_px);
            state.visible = HashSet::from([page_index]);
        }
        viewer
            .zoom_label
            .set_text(&format!("{:.0}%", zoom * 100.0));
        paint_page(viewer, cr, page_index, width_px, (x, y, pw, ph), true);
        cr.set_source_rgba(0.20, 0.52, 0.89, 0.9);
        cr.set_line_width(1.5);
        cr.rectangle(x, y, pw, ph);
        let _ = cr.stroke();
        return;
    }
    // GTK does not clip a scrolled drawing area to the viewport, so use the scroll position.
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    let (view_x1, view_y1) = (h.value(), v.value());
    let (view_x2, view_y2) = (h.value() + h.page_size(), v.value() + v.page_size());
    let (mx, my) = viewer.margin();
    let (zoom, focused, rows, cols, count, page_width, page_height) = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        (
            state.zoom,
            state.focused,
            active.rows,
            active.cols,
            active.cells.len(),
            active.page_width,
            active.page_height,
        )
    };
    let pw = page_width * zoom;
    let ph = page_height * zoom;
    let width_px = (((pw * scale) / 8.0).ceil() * 8.0).max(8.0) as u32;
    let span = |start: f64, margin: f64, size: f64, lo: f64, hi: f64, n: usize| {
        let first = (((lo - margin) / (size + PAGE_GAP_PX)).floor().max(0.0) as usize).min(n.saturating_sub(1));
        let last = (((hi - margin) / (size + PAGE_GAP_PX)).floor().max(0.0) as usize).min(n.saturating_sub(1));
        let _ = start;
        (first, last)
    };
    let (col_first, col_last) = span(0.0, mx, pw, view_x1, view_x2, cols);
    let (row_first, row_last) = span(0.0, my, ph, view_y1, view_y2, rows);
    // Drop stale canvas jobs; the pages still needed are requested again below.
    viewer.state.borrow_mut().pending.retain(|(_, w)| *w != width_px);
    let mut visible = HashSet::new();
    for row in row_first..=row_last {
        for col in col_first..=col_last {
            let page_index = row * cols + col;
            if page_index >= count {
                continue;
            }
            let (x, y) = viewer.cell_origin(row, col);
            if x + pw < view_x1 || x > view_x2 || y + ph < view_y1 || y > view_y2 {
                continue;
            }
            visible.insert(page_index);
            paint_page(viewer, cr, page_index, width_px, (x, y, pw, ph), true);
            if (row, col) == focused {
                cr.set_source_rgba(0.20, 0.52, 0.89, 0.9);
                cr.set_line_width(2.0);
            } else {
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
                cr.set_line_width(1.0);
            }
            cr.rectangle(x, y, pw, ph);
            let _ = cr.stroke();
        }
    }
    // Prefetch the ring of pages around the viewport so scrolling finds them ready.
    for row in row_first.saturating_sub(1)..=(row_last + 1).min(rows.saturating_sub(1)) {
        for col in col_first.saturating_sub(1)..=(col_last + 1).min(cols.saturating_sub(1)) {
            let page_index = row * cols + col;
            if page_index < count && !visible.contains(&page_index) {
                visible.insert(page_index);
                viewer.request_render(page_index, width_px, false);
            }
        }
    }
    viewer.state.borrow_mut().visible = visible;
}

/// Returns the minimap cell width, cell height, gap and total size for the whole grid.
///
/// Cells keep the page aspect ratio unless the grid is too tall, in which case
/// they are squashed so the minimap never outgrows its box.
fn minimap_geometry(active: &ActivePageSet) -> (f64, f64, f64, f64, f64) {
    let aspect = active.page_height / active.page_width;
    let (cols, rows) = (active.cols as f64, active.rows as f64);
    let fit = |gap: f64| {
        let cell_w = ((MINIMAP_MAX_WIDTH_PX - gap * (cols - 1.0)) / cols).min(40.0);
        let cell_h = ((MINIMAP_MAX_HEIGHT_PX - gap * (rows - 1.0)) / rows).min(cell_w * aspect);
        (cell_w, cell_h)
    };
    let (w2, h2) = fit(2.0);
    let gap = if w2 >= 6.0 && h2 >= 6.0 { 2.0 } else { 0.0 };
    let (cell_w, cell_h) = fit(gap);
    let total_w = cols * cell_w + (cols - 1.0) * gap;
    let total_h = rows * cell_h + (rows - 1.0) * gap;
    (cell_w, cell_h, gap, total_w, total_h)
}

/// Draws the minimap with the visible region highlighted.
fn draw_minimap(viewer: &Rc<Viewer>, cr: &cairo::Context, width: i32, height: i32) {
    let state = viewer.state.borrow();
    let Some(active) = &state.active else { return };
    let (cell_w, cell_h, gap, total_w, total_h) = minimap_geometry(active);
    let origin_x = (f64::from(width) - total_w) / 2.0;
    let origin_y = (f64::from(height) - total_h) / 2.0;
    let focused = state.focused;
    let thumb_width_px = (cell_w * 2.0).ceil().max(8.0) as u32;
    let aspect_kept = cell_h >= cell_w * (active.page_height / active.page_width) * 0.95;
    let draw_thumbs = cell_w >= MINIMAP_THUMBNAIL_MIN_PX && aspect_kept;
    let individual = cell_h >= 3.0;
    let (rows, cols, count) = (active.rows, active.cols, active.cells.len());
    drop(state);

    // Background for the whole grid; huge grids stop here and show only structure.
    cr.set_source_rgb(1.0, 1.0, 1.0);
    cr.rectangle(origin_x, origin_y, total_w, total_h);
    let _ = cr.fill();
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
    cr.set_line_width(0.5);
    if individual {
        for page_index in 0..count {
            let (row, col) = (page_index / cols, page_index % cols);
            let x = origin_x + col as f64 * (cell_w + gap);
            let y = origin_y + row as f64 * (cell_h + gap);
            if draw_thumbs {
                let surface = viewer.state.borrow().cache.get(&(page_index, thumb_width_px)).cloned();
                match surface {
                    Some(surface) => {
                        let _ = cr.save();
                        cr.translate(x, y);
                        let factor = cell_w / f64::from(surface.width());
                        cr.scale(factor, factor);
                        let _ = cr.set_source_surface(&surface, 0.0, 0.0);
                        let _ = cr.paint();
                        let _ = cr.restore();
                    }
                    None => viewer.request_render(page_index, thumb_width_px, false),
                }
                cr.set_source_rgba(0.0, 0.0, 0.0, 0.35);
            }
            cr.rectangle(x, y, cell_w, cell_h);
            let _ = cr.stroke();
        }
    } else {
        for col in 1..cols {
            let x = origin_x + col as f64 * (cell_w + gap) - gap / 2.0;
            cr.move_to(x, origin_y);
            cr.line_to(x, origin_y + total_h);
        }
        cr.rectangle(origin_x, origin_y, total_w, total_h);
        let _ = cr.stroke();
    }
    let _ = rows;
    let x = origin_x + focused.1 as f64 * (cell_w + gap);
    let y = origin_y + focused.0 as f64 * (cell_h + gap);
    cr.set_source_rgba(0.20, 0.52, 0.89, 0.30);
    cr.rectangle(x, y, cell_w, cell_h.max(2.0));
    let _ = cr.fill();

    // Outline the area currently visible in the main canvas.
    let (content_w, content_h) = viewer.content_size();
    let (mx, my) = viewer.margin();
    if content_w > 0.0 && content_h > 0.0 && !viewer.state.borrow().single {
        let h = viewer.scroller.hadjustment();
        let v = viewer.scroller.vadjustment();
        let sx = total_w / (content_w - mx * 2.0).max(1.0);
        let sy = total_h / (content_h - my * 2.0).max(1.0);
        let vx = origin_x + (h.value() - mx) * sx;
        let vy = origin_y + (v.value() - my) * sy;
        let vw = h.page_size() * sx;
        let vh = v.page_size() * sy;
        cr.set_source_rgba(0.20, 0.52, 0.89, 0.95);
        cr.set_line_width(1.5);
        cr.rectangle(vx, vy, vw.max(3.0), vh.max(3.0));
        let _ = cr.stroke();
    }
}

/// Moves the main view to the grid position under a minimap point.
fn jump_from_minimap(viewer: &Rc<Viewer>, x: f64, y: f64) {
    let (total_w, total_h, width, height) = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        let (_, _, _, total_w, total_h) = minimap_geometry(active);
        (
            total_w,
            total_h,
            f64::from(viewer.minimap.width()),
            f64::from(viewer.minimap.height()),
        )
    };
    let (content_w, content_h) = viewer.content_size();
    let (mx, my) = viewer.margin();
    let origin_x = (width - total_w) / 2.0;
    let origin_y = (height - total_h) / 2.0;
    let fx = ((x - origin_x) / total_w.max(1.0)).clamp(0.0, 1.0);
    let fy = ((y - origin_y) / total_h.max(1.0)).clamp(0.0, 1.0);
    let center_x = mx + fx * (content_w - mx * 2.0);
    let center_y = my + fy * (content_h - my * 2.0);
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    viewer.animate_to(
        (center_x - h.page_size() / 2.0).clamp(0.0, (h.upper() - h.page_size()).max(0.0)),
        (center_y - v.page_size() / 2.0).clamp(0.0, (v.upper() - v.page_size()).max(0.0)),
        false,
    );
}

/// Moves focus by a number of rows and columns and scrolls there.
fn move_focus(viewer: &Rc<Viewer>, d_row: isize, d_col: isize) {
    let target = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        let row = (state.focused.0 as isize + d_row).clamp(0, active.rows as isize - 1) as usize;
        let col = (state.focused.1 as isize + d_col).clamp(0, active.cols as isize - 1) as usize;
        (row, col)
    };
    viewer.state.borrow_mut().focused = target;
    if viewer.state.borrow().single {
        viewer.update_status();
        viewer.canvas.queue_draw();
        viewer.minimap.queue_draw();
        return;
    }
    viewer.suppress_scroll_sync.set(true);
    viewer.update_status();
    viewer.canvas.queue_draw();
    viewer.scroll_to_cell(target.0, target.1, true);
    let release = viewer.clone();
    glib::timeout_add_local_once(Duration::from_millis(320), move || {
        release.suppress_scroll_sync.set(false);
    });
}

/// Moves focus to the previous or next page in reading order.
fn step_page(viewer: &Rc<Viewer>, delta: isize) {
    let target = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        let current = state.focused.0 * active.cols + state.focused.1;
        let next = (current as isize + delta).clamp(0, active.cells.len() as isize - 1) as usize;
        (next / active.cols, next % active.cols)
    };
    let (row, col) = viewer.state.borrow().focused;
    move_focus(viewer, target.0 as isize - row as isize, target.1 as isize - col as isize);
}

/// Builds the page-set viewer widget.
pub(crate) fn build(config: GridViewerConfig) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    // Toolbar: page-set switcher on the left, zoom and actions on the right.
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.set_margin_start(12);
    toolbar.set_margin_end(12);
    toolbar.set_margin_top(8);
    toolbar.set_margin_bottom(8);
    let back_button = gtk::Button::with_label("‹ Page sets");
    back_button.set_tooltip_text(Some("Show all page sets"));
    let selector = gtk::DropDown::new(Some(gtk::StringList::new(&[])), gtk::Expression::NONE);
    selector.set_tooltip_text(Some("Choose the page set to view"));
    let spacer = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    spacer.set_hexpand(true);
    let zoom_out = gtk::Button::from_icon_name("zoom-out-symbolic");
    zoom_out.set_tooltip_text(Some("Zoom out"));
    let zoom_label = gtk::Label::new(Some("100%"));
    zoom_label.set_width_chars(5);
    let zoom_in = gtk::Button::from_icon_name("zoom-in-symbolic");
    zoom_in.set_tooltip_text(Some("Zoom in"));
    let fit_button = gtk::Button::with_label("Fit");
    fit_button.set_tooltip_text(Some("Fit one page in the window"));
    let edit_button = gtk::Button::with_label("Edit Page Set");
    edit_button.add_css_class("suggested-action");
    toolbar.append(&back_button);
    toolbar.append(&selector);
    toolbar.append(&spacer);
    toolbar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    toolbar.append(&zoom_out);
    toolbar.append(&zoom_label);
    toolbar.append(&zoom_in);
    toolbar.append(&fit_button);
    toolbar.append(&edit_button);
    root.append(&toolbar);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let canvas = gtk::DrawingArea::new();
    canvas.set_focusable(true);
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_kinetic_scrolling(true);
    scroller.set_child(Some(&canvas));
    let minimap = gtk::DrawingArea::new();
    minimap.set_content_width(MINIMAP_MAX_WIDTH_PX as i32 + 16);
    minimap.set_content_height(MINIMAP_MAX_HEIGHT_PX as i32 + 16);
    minimap.set_halign(gtk::Align::End);
    minimap.set_valign(gtk::Align::End);
    minimap.set_margin_end(24);
    minimap.set_margin_bottom(20);
    minimap.add_css_class("card");
    let overlay = gtk::Overlay::new();
    overlay.set_child(Some(&scroller));
    overlay.add_overlay(&minimap);
    overlay.set_vexpand(true);
    root.append(&overlay);

    let status_label = gtk::Label::new(None);
    status_label.set_xalign(0.0);
    status_label.set_margin_start(12);
    status_label.set_margin_top(4);
    status_label.set_margin_bottom(4);
    status_label.add_css_class("dim-label");
    root.append(&status_label);

    let initial_index = config
        .initial_page_set_id
        .as_ref()
        .and_then(|id| {
            config
                .page_sets
                .borrow()
                .iter()
                .position(|page_set| &page_set.page_id == id)
        })
        .unwrap_or(0);
    let viewer = Rc::new(Viewer {
        state: RefCell::new(ViewerState {
            active_index: initial_index,
            active: None,
            zoom: 1.0,
            focused: (0, 0),
            cache: HashMap::new(),
            pending: Vec::new(),
            render_scheduled: false,
            generation: 0,
            animation: None,
            fitted: false,
            user_zoomed: false,
            single: false,
            visible: HashSet::new(),
        }),
        config,
        scroller: scroller.clone(),
        canvas: canvas.clone(),
        minimap: minimap.clone(),
        zoom_label,
        zoom_in_button: zoom_in.clone(),
        zoom_out_button: zoom_out.clone(),
        status_label,
        selector: selector.clone(),
        suppress_scroll_sync: Cell::new(false),
    });

    {
        let viewer = viewer.clone();
        canvas.set_draw_func(move |_, cr, _, _| draw_canvas(&viewer, cr));
    }
    {
        let viewer = viewer.clone();
        minimap.set_draw_func(move |_, cr, w, h| draw_minimap(&viewer, cr, w, h));
    }
    for adjustment in [scroller.hadjustment(), scroller.vadjustment()] {
        let viewer = viewer.clone();
        let last_page_size = Cell::new(0.0_f64);
        adjustment.connect_changed(move |adjustment| {
            // React only to viewport resizes, not to our own content-size updates.
            if (adjustment.page_size() - last_page_size.get()).abs() > 0.5 {
                last_page_size.set(adjustment.page_size());
                let refit = {
                    let state = viewer.state.borrow();
                    !state.user_zoomed && !state.single
                };
                if refit {
                    viewer.refit();
                } else {
                    viewer.update_canvas_size();
                }
            }
        });
    }
    for adjustment in [scroller.hadjustment(), scroller.vadjustment()] {
        let viewer = viewer.clone();
        adjustment.connect_value_changed(move |_| viewer.sync_focus_from_scroll());
    }
    {
        let viewer = viewer.clone();
        selector.connect_selected_notify(move |selector| {
            let index = selector.selected() as usize;
            if index < viewer.config.page_sets.borrow().len() && viewer.state.borrow().active_index != index {
                viewer.show_page_set(index);
            }
        });
    }
    {
        let on_show_list = viewer.config.on_show_list.clone();
        back_button.connect_clicked(move |_| on_show_list());
    }
    {
        let weak = Rc::downgrade(&viewer);
        let apply: Rc<dyn Fn(ViewerOptions)> = Rc::new(move |options| {
            if let Some(viewer) = weak.upgrade() {
                viewer.minimap.set_visible(options.minimap);
                let canvas = viewer.canvas.clone();
                glib::idle_add_local_once(move || {
                    canvas.grab_focus();
                });
                if viewer.state.borrow().single != options.single {
                    viewer.set_single(options.single);
                }
            }
        });
        APPLY_OPTIONS.with(|slot| *slot.borrow_mut() = Some(apply.clone()));
        apply(view_options());
    }
    {
        let viewer = viewer.clone();
        zoom_in.connect_clicked(move |_| {
            let zoom = viewer.state.borrow().zoom * ZOOM_STEP;
            viewer.set_zoom(zoom);
        });
    }
    {
        let viewer = viewer.clone();
        zoom_out.connect_clicked(move |_| {
            let zoom = viewer.state.borrow().zoom / ZOOM_STEP;
            viewer.set_zoom(zoom);
        });
    }
    {
        let viewer = viewer.clone();
        fit_button.connect_clicked(move |_| {
            viewer.refit();
        });
    }
    {
        let viewer = viewer.clone();
        edit_button.connect_clicked(move |_| {
            let index = viewer.state.borrow().active_index;
            (viewer.config.on_edit)(index);
        });
    }

    // Click focuses the canvas and the page under the pointer.
    let click = gtk::GestureClick::new();
    {
        let canvas = canvas.clone();
        click.connect_pressed(move |_, _, _, _| {
            canvas.grab_focus();
        });
    }
    canvas.add_controller(click);

    // Keyboard: arrows jump between pages, +/- zoom, 0 fits.
    let keys = gtk::EventControllerKey::new();
    {
        let viewer = viewer.clone();
        keys.connect_key_pressed(move |_, key, _, _| {
            use gtk::gdk::Key;
            match key {
                Key::Left => move_focus(&viewer, 0, -1),
                Key::Right => move_focus(&viewer, 0, 1),
                Key::Up => move_focus(&viewer, -1, 0),
                Key::Down => move_focus(&viewer, 1, 0),
                Key::Page_Up => step_page(&viewer, -1),
                Key::Page_Down => step_page(&viewer, 1),
                Key::Home => {
                    viewer.state.borrow_mut().focused = (0, 0);
                    move_focus(&viewer, 0, 0);
                }
                Key::plus | Key::equal | Key::KP_Add => {
                    let zoom = viewer.state.borrow().zoom * ZOOM_STEP;
                    viewer.set_zoom(zoom);
                }
                Key::minus | Key::KP_Subtract => {
                    let zoom = viewer.state.borrow().zoom / ZOOM_STEP;
                    viewer.set_zoom(zoom);
                }
                Key::_0 => viewer.refit(),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
    }
    canvas.add_controller(keys);

    // Ctrl + wheel zooms; a plain wheel scrolls.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    {
        let viewer = viewer.clone();
        wheel.connect_scroll(move |controller, _, dy| {
            if viewer.state.borrow().single {
                step_page(&viewer, if dy > 0.0 { 1 } else { -1 });
                return glib::Propagation::Stop;
            }
            if controller
                .current_event_state()
                .contains(gtk::gdk::ModifierType::CONTROL_MASK)
            {
                let zoom = viewer.state.borrow().zoom * if dy < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP };
                viewer.set_zoom(zoom);
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    scroller.add_controller(wheel);

    // Minimap click and drag jump around the grid.
    let drag = gtk::GestureDrag::new();
    let drag_origin = Rc::new(Cell::new((0.0, 0.0)));
    {
        let viewer = viewer.clone();
        let drag_origin = drag_origin.clone();
        drag.connect_drag_begin(move |_, x, y| {
            drag_origin.set((x, y));
            jump_from_minimap(&viewer, x, y);
        });
    }
    {
        let viewer = viewer.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            let (x, y) = drag_origin.get();
            jump_from_minimap(&viewer, x + dx, y + dy);
        });
    }
    minimap.add_controller(drag);

    viewer.show_page_set(initial_index);
    viewer.refresh_pills();
    // Keep the viewer alive as long as the root widget exists.
    unsafe {
        root.set_data("grid-viewer", viewer.clone());
    }
    let first_focus = canvas.clone();
    glib::idle_add_local_once(move || {
        first_focus.grab_focus();
    });
    root.upcast()
}
