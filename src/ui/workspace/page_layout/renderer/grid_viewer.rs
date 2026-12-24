//! Page-set viewer: a zoomable 2D grid of rendered pages with a minimap.
//!
//! One page is centered with slivers of its neighbors visible. The user can
//! scroll smoothly, jump page to page with the arrow keys, zoom, and click the
//! minimap to move around the grid.

use crate::ui::workspace::zoom_bar::{ZoomActions, ZoomBar, ZoomMode};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::render_pool::{OutputTarget, Priority, RenderPool, Submission};
use crate::state::PageLayoutV1;
use crate::ui::workspace::page_layout::renderer::raster_worker::{RasterOutput, RasterTask, raster_worker_factory};
use crate::ui::workspace::page_layout::common::layout_adapter::PageSetSummary;
use crate::ui::workspace::page_layout::renderer::cairo_draw::PageBitmapV1;
use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPlanV1, derive_page_render_plan};

/// Space around the page grid; the part beyond the gap shows neighboring pages.
const GRID_MARGIN_PX: f64 = 72.0;
/// Memory the rendered page bitmaps and thumbnails may use before old ones are dropped.
const CACHE_BYTE_BUDGET: usize = 256 * 1024 * 1024;

/// Widths, in pixels, that minimap thumbnails are rendered at. Each thumbnail uses the smallest
/// one that is wide enough, so a change of zoom reuses the thumbnails already made.
const THUMBNAIL_WIDTHS_PX: [u32; 6] = [48, 64, 96, 128, 192, 256];
/// Most thumbnails kept; the least recently drawn ones go first when there are more.
const THUMBNAIL_LIMIT: usize = 3000;

/// Space between neighboring pages.
const PAGE_GAP_PX: f64 = 28.0;
const MIN_ZOOM: f64 = 0.1;
const MAX_ZOOM: f64 = 4.0;
/// A page whose bitmap would have more pixels than this is not rendered whole. Only the part in
/// view is rendered, with a small whole-page bitmap shown in its place until that part is ready.
const BIG_PAGE_PX: f64 = 6_000_000.0;
/// Width of the small whole-page bitmap shown while the detail of a big page is rendered.
const STANDIN_WIDTH_PX: u32 = 1400;
/// Rendered detail areas snap to multiples of this many pixels, so small scrolls reuse them.
const DETAIL_ALIGN_PX: i32 = 64;
const ZOOM_STEP: f64 = 1.2;
/// How long the zoom must stay still before pages are rendered again at the new size. While zoom
/// steps keep coming, the bitmaps already rendered are scaled to fit, so the zoom stays smooth.
const ZOOM_SETTLE_MS: u64 = 200;
/// How long the viewport's size must stay the same after a rebuild before the restored place counts as final. Until
/// then the place is put back after each change of size, as the panels around the pages take a few frames to settle.
const PLACE_SETTLE_MS: u64 = 300;
/// How long an animated scroll takes.
pub(crate) const SCROLL_ANIMATION_SECONDS: f64 = 0.3;
/// Width of the minimap pane.
const MINIMAP_WIDTH_PX: f64 = 150.0;
/// Space around the minimap grid.
const MINIMAP_PAD_PX: f64 = 8.0;

/// View options shared with the View menu.
#[derive(Clone, Copy, Debug)]
pub(crate) struct ViewerOptions {
    /// Show one page at a time instead of continuous scrolling.
    pub(crate) single: bool,
    /// Show the page minimap.
    pub(crate) minimap: bool,
}

/// Where the user is in a page set, in terms that still mean something when its pages have changed.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct ViewPlace {
    page_set_id: String,
    mode: ZoomMode,
    zoom: f64,
    /// Row and column of the page in the grid.
    page: (usize, usize),
    /// The point of that page in the middle of the viewport, as shares of its width and height.
    point: (f64, f64),
}

/// The page grid along one axis, in canvas pixels.
#[derive(Clone, Copy)]
struct Axis {
    margin: f64,
    page: f64,
    /// Pages along the axis.
    count: usize,
    viewport: f64,
}

impl Axis {
    fn content(&self) -> f64 {
        self.margin * 2.0 + self.count as f64 * self.page + (self.count.max(1) - 1) as f64 * PAGE_GAP_PX
    }

    /// The share of page `index` that is in the middle of the viewport at a scroll position.
    fn share_at(&self, index: usize, scroll: f64) -> f64 {
        (scroll + self.viewport / 2.0 - self.margin - index as f64 * (self.page + PAGE_GAP_PX)) / self.page
    }

    /// The nearest possible scroll position that has a share of page `index` in the middle of the viewport.
    fn scroll_to(&self, index: usize, share: f64) -> f64 {
        let middle = self.margin + index as f64 * (self.page + PAGE_GAP_PX) + share * self.page;
        (middle - self.viewport / 2.0).clamp(0.0, (self.content().ceil() - self.viewport).max(0.0))
    }
}

thread_local! {
    /// The viewer built last.
    static OPEN_VIEWER: RefCell<std::rc::Weak<Viewer>> = const { RefCell::new(std::rc::Weak::new()) };
    /// Zooms the open viewer for one wheel notch; returns whether a viewer took the event.
    static WHEEL_ZOOM: RefCell<Option<Rc<dyn Fn(f64) -> bool>>> = const { RefCell::new(None) };
    static OPTIONS: Cell<ViewerOptions> = const { Cell::new(ViewerOptions { single: false, minimap: true }) };
    static APPLY_OPTIONS: RefCell<Option<Rc<dyn Fn(ViewerOptions)>>> = const { RefCell::new(None) };
}

/// Zooms the open page viewer for a Ctrl + wheel turn; returns false when no viewer is showing,
/// so the application can zoom something else instead.
pub(crate) fn zoom_with_wheel(delta_y: f64) -> bool {
    let zoom = WHEEL_ZOOM.with(|slot| slot.borrow().clone());
    zoom.is_some_and(|zoom| zoom(delta_y))
}

/// Where the user is in the open viewer, for the viewer that is about to replace it. `None` when no viewer is in a
/// window, as when the page set list or the editor shows.
pub(crate) fn current_place() -> Option<ViewPlace> {
    let viewer = OPEN_VIEWER.with(|open| open.borrow().upgrade())?;
    viewer.paint.root()?;
    viewer.place()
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
    /// Where the user was before the view was rebuilt. Used only when it is in the page set shown first.
    pub(crate) initial_place: Option<ViewPlace>,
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
}

/// Rendered state for the active page set.
struct ActivePageSet {
    plan: Arc<PageRenderPlanV1>,
    cells: Vec<GridCell>,
    rows: usize,
    cols: usize,
    page_width: f64,
    page_height: f64,
}

/// A rendered part of one big page, in pixels of the page drawn `width_px` wide.
struct Detail {
    width_px: u32,
    rect: (i32, i32, i32, i32),
    surface: cairo::ImageSurface,
    /// Drawn while an image was still being processed.
    incomplete: bool,
}

/// A minimap thumbnail and the minimap paint that last used it.
struct Thumbnail {
    surface: cairo::ImageSurface,
    last_used: u64,
}

/// A queued render of part of a big page.
#[derive(Clone, PartialEq)]
struct DetailJob {
    page_index: usize,
    width_px: u32,
    rect: (i32, i32, i32, i32),
}

/// Mutable viewer state shared by the widgets.
struct ViewerState {
    /// Width of the minimap panel, which the user can change by dragging its divider.
    minimap_width: f64,
    active_index: usize,
    active: Option<ActivePageSet>,
    zoom: f64,
    focused: (usize, usize),
    cache: HashMap<(usize, u32), cairo::ImageSurface>,
    /// Cached bitmaps drawn while an image was still being processed; redone once it finishes.
    incomplete: HashSet<(usize, u32)>,
    /// The finished-image job count the cache was last checked against.
    seen_jobs: u64,
    /// Whole-page renders on their way from the pool, each with the flag that cancels it.
    in_flight_pages: HashMap<(usize, u32), Arc<AtomicBool>>,
    /// Rendered parts of big pages, one per page.
    detail: HashMap<usize, Detail>,
    /// Parts of big pages on their way from the pool, one per page.
    in_flight_details: HashMap<usize, (DetailJob, Arc<AtomicBool>)>,
    /// Whether finished renders are being collected on a timer.
    collecting: bool,
    /// The workers that draw pages, shared with nothing else.
    pool: RenderPool<RasterTask, RasterOutput>,
    generation: u64,
    animation: Option<glib::SourceId>,
    fitted: bool,
    /// Set once the user zooms, so resizes stop re-fitting the page.
    user_zoomed: bool,
    /// Fit zoom at the last viewport size, so resizes can scale the user's zoom.
    last_fit: f64,
    /// Show one page at a time, zoomed to fit.
    single: bool,
    /// Pages drawn by the last canvas paint; these are kept when the cache is trimmed.
    visible: HashSet<usize>,
    /// Minimap thumbnails, kept apart from the page bitmaps so the two never push each other out.
    thumbnails: HashMap<(usize, u32), Thumbnail>,
    in_flight_thumbnails: HashMap<(usize, u32), Arc<AtomicBool>>,
    /// Counts minimap paints; a thumbnail remembers the paint that last used it.
    thumbnail_clock: u64,
    /// Where the pointer last was over the viewer, in viewport pixels; zooming stays put there.
    pointer: Option<(f64, f64)>,
    /// Where the scroll position is headed after a zoom, until the scroller catches up; a pinch
    /// zooms many times before it does, and each step must start from where the last left off.
    pending_scroll: Option<(f64, f64)>,
    scroll_scheduled: bool,
    /// Set while the zoom is changing: renders wait, and the timer ends the change once the zoom
    /// has been still for `ZOOM_SETTLE_MS`.
    zoom_settle: Option<glib::SourceId>,
    /// True while a pinch is held down. Renders wait for the whole pinch, however still the fingers
    /// are, and the quiet period only starts when the pinch ends.
    pinch_active: bool,
    /// The place to put back after a rebuild, until the size of the viewport has settled.
    restoring: Option<ViewPlace>,
    /// Ends the restoring once the size has been still for `PLACE_SETTLE_MS`.
    restore_settle: Option<glib::SourceId>,
}

/// Cancels every render on its way. A render not yet started is dropped by the pool.
fn cancel_in_flight(state: &mut ViewerState) {
    for cancel in state.in_flight_pages.values().chain(state.in_flight_thumbnails.values()) {
        cancel.store(true, Ordering::Relaxed);
    }
    for (_, cancel) in state.in_flight_details.values() {
        cancel.store(true, Ordering::Relaxed);
    }
    state.in_flight_pages.clear();
    state.in_flight_details.clear();
    state.in_flight_thumbnails.clear();
}

/// Cancels the renders of pages at other widths: the view no longer shows them at that size.
fn drop_stale_pages(state: &mut ViewerState, width_px: u32) {
    state.in_flight_pages.retain(|(_, width), cancel| {
        let keep = *width == width_px;
        if !keep {
            cancel.store(true, Ordering::Relaxed);
        }
        keep
    });
    state.in_flight_details.retain(|_, (job, cancel)| {
        let keep = job.width_px == width_px;
        if !keep {
            cancel.store(true, Ordering::Relaxed);
        }
        keep
    });
}

/// Drops rendered bitmaps that are not on screen, largest first, once they use too much memory.
///
/// Pages shown in the main view are never dropped. Dropping them would blank them, and drawing
/// them again asks for the same renders, which refills the cache.
fn trim_cache(state: &mut ViewerState) {
    let keep = state.visible.clone();
    trim_surfaces(&mut state.cache, &mut state.incomplete, &keep, CACHE_BYTE_BUDGET);
}

/// Drops the thumbnails that were used longest ago once there are too many; ones the latest
/// minimap paint used are always kept.
fn trim_thumbnails(state: &mut ViewerState) {
    let clock = state.thumbnail_clock;
    trim_thumbnail_map(&mut state.thumbnails, clock, THUMBNAIL_LIMIT);
}

fn trim_thumbnail_map(thumbnails: &mut HashMap<(usize, u32), Thumbnail>, clock: u64, limit: usize) {
    if thumbnails.len() <= limit {
        return;
    }
    let mut old: Vec<((usize, u32), u64)> = thumbnails
        .iter()
        .filter(|(_, thumbnail)| thumbnail.last_used != clock)
        .map(|(key, thumbnail)| (*key, thumbnail.last_used))
        .collect();
    old.sort_by_key(|(_, used)| *used);
    // Go a little under the limit, so the next thumbnail does not trim again.
    let excess = thumbnails.len() - limit * 9 / 10;
    for (key, _) in old.into_iter().take(excess) {
        thumbnails.remove(&key);
    }
}

/// Drops surfaces of pages outside `keep`, largest first, until they fit the byte budget.
fn trim_surfaces(
    cache: &mut HashMap<(usize, u32), cairo::ImageSurface>,
    incomplete: &mut HashSet<(usize, u32)>,
    keep: &HashSet<usize>,
    budget: usize,
) {
    let bytes = |surface: &cairo::ImageSurface| surface.width().max(0) as usize * surface.height().max(0) as usize * 4;
    let mut total: usize = cache.values().map(bytes).sum();
    if total <= budget {
        return;
    }
    let mut droppable: Vec<((usize, u32), usize)> = cache
        .iter()
        .filter(|((page, _), _)| !keep.contains(page))
        .map(|(key, surface)| (*key, bytes(surface)))
        .collect();
    droppable.sort_by_key(|(_, size)| std::cmp::Reverse(*size));
    for (key, size) in droppable {
        if total <= budget {
            break;
        }
        cache.remove(&key);
        incomplete.remove(&key);
        total = total.saturating_sub(size);
    }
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
        objects: crate::ui::workspace::page_layout::common::layout_adapter::objects_with_database_labels(&page_set.objects),
        ..PageLayoutV1::default()
    };
    let assets = page_set.assets.borrow();
    let attachments = page_set.attachments.borrow();
    let (query_names, query_results) =
        crate::ui::workspace::page_layout::common::layout_adapter::plan_queries_for_page_set(page_set);
    let result_refs: Vec<Option<&crate::state::QueryResult>> =
        query_results.iter().map(Option::as_ref).collect();
    let plan = derive_page_render_plan(
        report_title,
        &query_names,
        &layout,
        &assets,
        &attachments,
        page_set.report_file_path.as_deref(),
        &result_refs,
    )
    .ok()?;

    // The table's horizontal page count is the grid width; rows follow in reading order.
    let cols = plan
        .pages
        .first()
        .and_then(|page| {
            page.widgets.iter().find_map(|widget| match &widget.source {
                crate::state::PageObjectKindV1::QueryTable(table) => Some(
                    crate::ui::workspace::page_layout::common::query_table::paginate_query_table_columns_fit(
                        &table.table.columns,
                        crate::state::length_to_points(widget.bounds.width),
                        crate::ui::workspace::page_layout::common::query_table::ColumnFit::from_table(&table.table),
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
        plan: Arc::new(plan),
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
    /// Spacer inside the scroller that gives it the size of the whole page grid; nothing is drawn on it.
    canvas: gtk::DrawingArea,
    /// The pages, drawn at the size of the viewport underneath the scroller.
    paint: gtk::DrawingArea,
    minimap: gtk::DrawingArea,
    minimap_scroller: gtk::ScrolledWindow,
    minimap_pane: gtk::Box,
    /// The zoom controls in the toolbar.
    zoom_bar: Rc<ZoomBar>,
    status_label: gtk::Label,
    selector: gtk::DropDown,
    /// The drop-down's list, edited in place so GTK never has to swap the whole model.
    selector_model: gtk::StringList,
    suppress_scroll_sync: Cell<bool>,
    /// Set while the page-set drop-down is rebuilt, so its change signal is ignored.
    updating_selector: Cell<bool>,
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

    /// The page grid along both axes, or `None` before the viewport has a size.
    fn axes(&self) -> Option<(Axis, Axis)> {
        let (width, height) = (self.scroller.hadjustment().page_size(), self.scroller.vadjustment().page_size());
        if width <= 1.0 || height <= 1.0 {
            return None;
        }
        let (mx, my) = self.margin();
        let state = self.state.borrow();
        let active = state.active.as_ref()?;
        Some((
            Axis { margin: mx, page: active.page_width * state.zoom, count: active.cols, viewport: width },
            Axis { margin: my, page: active.page_height * state.zoom, count: active.rows, viewport: height },
        ))
    }

    /// Where the user is now. While an earlier place is still being put back, that is the answer.
    fn place(&self) -> Option<ViewPlace> {
        if let Some(place) = &self.state.borrow().restoring {
            return Some(place.clone());
        }
        let (across, down) = self.axes()?;
        let state = self.state.borrow();
        let (row, col) = state.focused;
        let (x, y) = state
            .pending_scroll
            .unwrap_or_else(|| (self.scroller.hadjustment().value(), self.scroller.vadjustment().value()));
        Some(ViewPlace {
            page_set_id: self.config.page_sets.borrow().get(state.active_index)?.page_id.clone(),
            mode: self.zoom_bar.mode(),
            zoom: state.zoom,
            page: (row, col),
            // One page at a time has no scroll position, and starts from the middle when scrolling is switched on.
            point: if state.single { (0.5, 0.5) } else { (across.share_at(col, x), down.share_at(row, y)) },
        })
    }

    /// Goes to the place being restored, as near as the pages there are now allow. Does nothing before the viewport
    /// has a size: the place is kept until it does.
    fn put_back_place(self: &Rc<Self>) {
        let Some(place) = self.state.borrow().restoring.clone() else { return };
        if self.scroller.hadjustment().page_size() <= 1.0 || self.scroller.vadjustment().page_size() <= 1.0 {
            return;
        }
        let single = self.state.borrow().single;
        let fits = single || place.mode == ZoomMode::Fit;
        let zoom = if fits { self.fit_zoom() } else { place.zoom };
        let page = {
            let mut state = self.state.borrow_mut();
            let Some((rows, cols)) = state.active.as_ref().map(|active| (active.rows, active.cols)) else { return };
            state.zoom = zoom;
            state.last_fit = if fits { zoom } else { state.last_fit };
            state.user_zoomed = !fits;
            state.focused = (place.page.0.min(rows.saturating_sub(1)), place.page.1.min(cols.saturating_sub(1)));
            state.focused
        };
        self.zoom_bar.set_mode(if fits { ZoomMode::Fit } else { place.mode });
        self.update_canvas_size();
        if !single && let Some((across, down)) = self.axes() {
            for (adjustment, axis, index, share) in [
                (self.scroller.hadjustment(), across, page.1, place.point.0),
                (self.scroller.vadjustment(), down, page.0, place.point.1),
            ] {
                // The scroller learns the new size of the pages in its next layout. Told now, it takes the position at
                // once, so the pages are never drawn anywhere else first.
                adjustment.set_upper(axis.content().ceil().max(axis.viewport));
                adjustment.set_value(axis.scroll_to(index, share));
            }
        }
        self.update_status();
        let viewer = self.clone();
        let settle = glib::timeout_add_local_once(Duration::from_millis(PLACE_SETTLE_MS), move || {
            viewer.state.borrow_mut().restore_settle = None;
            viewer.state.borrow_mut().restoring = None;
            sync_minimap_scroll(&viewer);
            viewer.paint.queue_draw();
        });
        let previous = self.state.borrow_mut().restore_settle.replace(settle);
        if let Some(previous) = previous {
            previous.remove();
        }
    }

    /// Forgets the place being restored, because the user has moved on.
    fn stop_restoring(&self) {
        let settle = {
            let mut state = self.state.borrow_mut();
            state.restoring = None;
            state.restore_settle.take()
        };
        if let Some(settle) = settle {
            settle.remove();
        }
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
            let geometry = minimap_geometry(active, self.state.borrow().zoom, self.state.borrow().minimap_width);
            self.minimap
                .set_content_width((geometry.total_w + MINIMAP_PAD_PX * 2.0).ceil() as i32);
            self.minimap
                .set_content_height((geometry.total_h + MINIMAP_PAD_PX * 2.0).ceil() as i32);
        }
        self.paint.queue_draw();
        self.minimap.queue_draw();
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
        let label = active
            .plan
            .pages
            .get(number - 1)
            .map(|page| page.number_label.clone())
            .filter(|label| !label.is_empty())
            .unwrap_or_else(|| number.to_string());
        self.status_label.set_text(&format!(
            "Page {label}   ·   sheet {number} of {}   ·   row {}, column {}",
            active.cells.len(),
            row + 1,
            column_label(col)
        ));
    }

    /// Hands a render to the pool, and makes sure its result is collected when it is ready.
    fn submit(self: &Rc<Self>, submission: Submission<RasterTask>) {
        self.state.borrow_mut().pool.submit(submission);
        self.ensure_collecting();
    }

    /// Collects finished renders on a timer while any are on their way.
    fn ensure_collecting(self: &Rc<Self>) {
        {
            let mut state = self.state.borrow_mut();
            if state.collecting {
                return;
            }
            state.collecting = true;
        }
        let viewer = self.clone();
        glib::timeout_add_local(Duration::from_millis(8), move || {
            viewer.collect_results();
            let mut state = viewer.state.borrow_mut();
            let idle = state.in_flight_pages.is_empty()
                && state.in_flight_details.is_empty()
                && state.in_flight_thumbnails.is_empty();
            if idle {
                state.collecting = false;
                glib::ControlFlow::Break
            } else {
                glib::ControlFlow::Continue
            }
        });
    }

    /// Takes in the renders the pool has finished, and redraws what they are for. A render for a page set that
    /// is no longer shown, or for a zoom that has since changed, is dropped.
    fn collect_results(self: &Rc<Self>) {
        let outputs = self.state.borrow().pool.take_results();
        if outputs.is_empty() {
            return;
        }
        for output in outputs {
            match output {
                RasterOutput::Page { generation, page_index, width_px, bitmap } => {
                    let key = (page_index, width_px);
                    let incomplete = bitmap.as_ref().is_some_and(|bitmap| bitmap.incomplete);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    state.in_flight_pages.remove(&key);
                    if let Some(surface) = surface.filter(|_| state.generation == generation) {
                        state.cache.insert(key, surface);
                        trim_cache(&mut state);
                        if incomplete {
                            state.incomplete.insert(key);
                        } else {
                            state.incomplete.remove(&key);
                        }
                    }
                }
                RasterOutput::Detail { generation, page_index, width_px, rect, bitmap } => {
                    let incomplete = bitmap.as_ref().is_some_and(|bitmap| bitmap.incomplete);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    if state
                        .in_flight_details
                        .get(&page_index)
                        .is_some_and(|(job, _)| job.width_px == width_px && job.rect == rect)
                    {
                        state.in_flight_details.remove(&page_index);
                    }
                    if let Some(surface) = surface.filter(|_| state.generation == generation) {
                        state.detail.insert(page_index, Detail { width_px, rect, surface, incomplete });
                    }
                }
                RasterOutput::Thumbnail { generation, page_index, width_px, bitmap } => {
                    let key = (page_index, width_px);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    state.in_flight_thumbnails.remove(&key);
                    if let Some(surface) = surface.filter(|_| state.generation == generation) {
                        let last_used = state.thumbnail_clock;
                        state.thumbnails.insert(key, Thumbnail { surface, last_used });
                        trim_thumbnails(&mut state);
                    }
                }
            }
        }
        self.paint.queue_draw();
        self.minimap.queue_draw();
    }

    /// Starts a render of one whole page at a quantized pixel width, unless it is drawn or on its way already.
    /// Renders wait while the zoom changes.
    fn request_render(self: &Rc<Self>, page_index: usize, width_px: u32, _front: bool) {
        if self.zooming() {
            return;
        }
        let key = (page_index, width_px);
        let (plan, generation) = {
            let state = self.state.borrow();
            if state.cache.contains_key(&key) || state.in_flight_pages.contains_key(&key) {
                return;
            }
            (state.active.as_ref().map(|active| active.plan.clone()), state.generation)
        };
        let Some(plan) = plan else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        self.state.borrow_mut().in_flight_pages.insert(key, cancel.clone());
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority: Priority::Interactive,
            cancel: Some(cancel),
            task: RasterTask::Page { generation, plan, page_index, width_px },
        });
    }

    /// Starts a render of part of a big page, replacing any part of that page on its way.
    fn request_detail(self: &Rc<Self>, job: DetailJob) {
        if self.zooming() {
            return;
        }
        let (plan, generation) = {
            let state = self.state.borrow();
            if state.in_flight_details.get(&job.page_index).is_some_and(|(queued, _)| *queued == job) {
                return;
            }
            (state.active.as_ref().map(|active| active.plan.clone()), state.generation)
        };
        let Some(plan) = plan else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        let superseded = self
            .state
            .borrow_mut()
            .in_flight_details
            .insert(job.page_index, (job.clone(), cancel.clone()));
        if let Some((_, old)) = superseded {
            old.store(true, Ordering::Relaxed);
        }
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority: Priority::Interactive,
            cancel: Some(cancel),
            task: RasterTask::Detail {
                generation,
                plan,
                page_index: job.page_index,
                width_px: job.width_px,
                rect: job.rect,
            },
        });
    }

    /// Starts a render of one minimap thumbnail. Thumbnails come after the pages in view.
    fn request_thumbnail(self: &Rc<Self>, page_index: usize, width_px: u32) {
        if self.zooming() {
            return;
        }
        let key = (page_index, width_px);
        let (plan, generation) = {
            let state = self.state.borrow();
            if state.thumbnails.contains_key(&key) || state.in_flight_thumbnails.contains_key(&key) {
                return;
            }
            (state.active.as_ref().map(|active| active.plan.clone()), state.generation)
        };
        let Some(plan) = plan else { return };
        let cancel = Arc::new(AtomicBool::new(false));
        self.state.borrow_mut().in_flight_thumbnails.insert(key, cancel.clone());
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority: Priority::Background,
            cancel: Some(cancel),
            task: RasterTask::Thumbnail { generation, plan, page_index, width_px },
        });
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
        self.stop_restoring();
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
        let started = std::time::Instant::now();
        let viewer = self.clone();
        let source = glib::timeout_add_local(Duration::from_millis(16), move || {
            // Progress follows the clock, so a slow frame does not stretch the animation.
            let t = (started.elapsed().as_secs_f64() / SCROLL_ANIMATION_SECONDS).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            h.set_value(start_x + (target_x - start_x) * eased);
            v.set_value(start_y + (target_y - start_y) * eased);
            if t >= 1.0 {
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
            self.paint.queue_draw();
        }
        self.minimap.queue_draw();
    }

    /// Zooms by a step on the user's say-so, around the pointer when it is over the viewer and
    /// otherwise around the center. The zoom controls then show no choice.
    /// Starts, or extends, a zoom change: renders wait until the zoom has been still for a moment.
    /// While a pinch is held down there is no quiet period to wait for, so no timer runs.
    fn begin_zoom(self: &Rc<Self>) {
        let previous = self.state.borrow_mut().zoom_settle.take();
        if let Some(previous) = previous {
            previous.remove();
        }
        if self.state.borrow().pinch_active {
            return;
        }
        let viewer = self.clone();
        let settle = glib::timeout_add_local(std::time::Duration::from_millis(ZOOM_SETTLE_MS), move || {
            viewer.end_zoom();
            glib::ControlFlow::Break
        });
        self.state.borrow_mut().zoom_settle = Some(settle);
    }

    /// The zoom has settled: pages are drawn again at the new size, and renders that waited resume.
    fn end_zoom(self: &Rc<Self>) {
        // The timer has fired, so there is nothing left to remove; renders may start again.
        self.state.borrow_mut().zoom_settle = None;
        self.paint.queue_draw();
        self.minimap.queue_draw();
    }

    /// True while the zoom is changing, when renders wait.
    fn zooming(&self) -> bool {
        let state = self.state.borrow();
        state.pinch_active || state.zoom_settle.is_some()
    }

    fn user_zoom_by(self: &Rc<Self>, factor: f64) {
        if self.state.borrow().single {
            return;
        }
        let (zoom, pointer) = {
            let state = self.state.borrow();
            (state.zoom * factor, state.pointer)
        };
        self.user_zoom_at(zoom, pointer);
    }

    /// Zooms to a level the user picked by hand.
    fn user_zoom_at(self: &Rc<Self>, zoom: f64, anchor: Option<(f64, f64)>) {
        self.set_zoom_at(zoom, anchor);
        self.zoom_bar.set_mode(ZoomMode::Manual);
    }

    /// Zooms to the original size.
    fn choose_actual_zoom(self: &Rc<Self>) {
        self.set_zoom_at(1.0, None);
        self.zoom_bar.set_mode(ZoomMode::Actual);
    }

    /// Changes zoom while keeping the point under `anchor` (in viewport pixels) fixed; the
    /// viewport center when there is none.
    fn set_zoom_at(self: &Rc<Self>, zoom: f64, anchor: Option<(f64, f64)>) {
        let zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        let old_zoom = self.state.borrow().zoom;
        if (zoom - old_zoom).abs() < 1e-6 {
            return;
        }
        self.stop_restoring();
        self.state.borrow_mut().user_zoomed = true;
        let ratio = zoom / old_zoom;
        let (anchor_x, anchor_y) = anchor.unwrap_or((h.page_size() / 2.0, v.page_size() / 2.0));
        let (old_mx, old_my) = self.margin();
        let (from_x, from_y) = self.state.borrow().pending_scroll.unwrap_or((h.value(), v.value()));
        let grid_x = (from_x + anchor_x - old_mx) * ratio;
        let grid_y = (from_y + anchor_y - old_my) * ratio;
        self.state.borrow_mut().zoom = zoom;
        self.begin_zoom();
        let (new_mx, new_my) = self.margin();
        let (target_x, target_y) = (grid_x + new_mx - anchor_x, grid_y + new_my - anchor_y);
        self.suppress_scroll_sync.set(true);
        self.update_canvas_size();
        let scheduled = {
            let mut state = self.state.borrow_mut();
            state.pending_scroll = Some((target_x.max(0.0), target_y.max(0.0)));
            std::mem::replace(&mut state.scroll_scheduled, true)
        };
        if !scheduled {
            let viewer = self.clone();
            glib::idle_add_local_once(move || {
                let pending = {
                    let mut state = viewer.state.borrow_mut();
                    state.scroll_scheduled = false;
                    state.pending_scroll.take()
                };
                if let Some((x, y)) = pending {
                    viewer.scroller.hadjustment().set_value(x);
                    viewer.scroller.vadjustment().set_value(y);
                }
                viewer.suppress_scroll_sync.set(false);
                viewer.sync_focus_from_scroll();
            });
        }
    }

    /// Chooses the zoom at which one page fits with neighbor slivers showing.
    fn fit_zoom(&self) -> f64 {
        let state = self.state.borrow();
        let Some(active) = &state.active else { return 1.0 };
        if state.single {
            let width = f64::from(self.paint.width()).max(200.0) - 24.0;
            let height = f64::from(self.paint.height()).max(200.0) - 24.0;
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
        self.stop_restoring();
        let zoom = self.fit_zoom();
        {
            let mut state = self.state.borrow_mut();
            state.zoom = zoom;
            state.last_fit = zoom;
            state.user_zoomed = false;
        }
        self.zoom_bar.set_mode(ZoomMode::Fit);
        self.update_canvas_size();
        let focused = self.state.borrow().focused;
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            if !viewer.state.borrow().single {
                viewer.scroll_to_cell(focused.0, focused.1, false);
            }
            sync_minimap_scroll(&viewer);
            viewer.paint.queue_draw();
        });
    }

    /// Turns one-page-at-a-time mode on or off.
    fn set_single(self: &Rc<Self>, single: bool) {
        self.state.borrow_mut().single = single;
        self.zoom_bar.widget().set_sensitive(!single);
        self.update_canvas_size();
        self.refit();
    }

    /// Switches the viewer to another page set.
    fn show_page_set(self: &Rc<Self>, index: usize) {
        self.stop_restoring();
        self.show_page_set_at(index, None);
    }

    /// Switches the viewer to another page set, at `place` when that is in it, and otherwise at its first page.
    fn show_page_set_at(self: &Rc<Self>, index: usize, place: Option<ViewPlace>) {
        let page_set = self.config.page_sets.borrow().get(index).cloned();
        let Some(page_set) = page_set else { return };
        let active = build_active(&page_set, &self.config.report_title);
        {
            let mut state = self.state.borrow_mut();
            state.active_index = index;
            state.active = active;
            state.cache.clear();
            state.detail.clear();
            state.incomplete.clear();
            state.thumbnails.clear();
            cancel_in_flight(&mut state);
            state.generation += 1;
            state.pool.set_minimum(usize::from(state.active.is_some()));
            state.focused = (0, 0);
            state.fitted = false;
            state.user_zoomed = false;
            state.restoring = place.filter(|place| place.page_set_id == page_set.page_id && state.active.is_some());
        }
        (self.config.on_page_set_changed)(page_set.page_id.clone());
        self.refresh_pills();
        let zoom = self.fit_zoom();
        self.state.borrow_mut().zoom = zoom;
        self.update_canvas_size();
        self.update_status();
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            if viewer.state.borrow().restoring.is_some() {
                viewer.put_back_place();
                return;
            }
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
        // Changing the list resets the selection and would re-enter show_page_set. The list is
        // edited in place, and only when it changed: replacing the drop-down's model while it
        // is handling its own selection crashes GTK.
        self.updating_selector.set(true);
        let current: Vec<String> = (0..self.selector_model.n_items())
            .filter_map(|position| self.selector_model.string(position))
            .map(|label| label.to_string())
            .collect();
        if current != labels {
            self.selector_model.splice(0, self.selector_model.n_items(), &refs);
        }
        if self.selector.selected() != active_index as u32 {
            self.selector.set_selected(active_index as u32);
        }
        self.updating_selector.set(false);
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
///
/// A page too big to render whole is drawn from a small whole-page bitmap, with the rendered part
/// that is in view painted over it. `view` is the visible area in the same coordinates as `rect`.
fn paint_page(
    viewer: &Rc<Viewer>,
    cr: &cairo::Context,
    page_index: usize,
    width_px: u32,
    rect: (f64, f64, f64, f64),
    front: bool,
    view: (f64, f64, f64, f64),
    scale: f64,
) {
    let (x, y, pw, ph) = rect;
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.16);
    cr.rectangle(x + 3.0, y + 3.0, pw, ph);
    let _ = cr.fill();
    let big = f64::from(width_px) * f64::from(width_px) * (ph / pw.max(1.0)) > BIG_PAGE_PX;
    // The size of bitmap that stands for the whole page.
    let whole_width = if big { width_px.min(STANDIN_WIDTH_PX) } else { width_px };
    let surface = {
        let state = viewer.state.borrow();
        state.cache.get(&(page_index, whole_width)).cloned().or_else(|| {
            state
                .cache
                .iter()
                .filter(|((index, _), _)| *index == page_index)
                .max_by_key(|(_, surface)| surface.width())
                .map(|(_, surface)| surface.clone())
        })
    };
    let exact = viewer.state.borrow().cache.contains_key(&(page_index, whole_width));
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
        viewer.request_render(page_index, whole_width, front);
    }
    if big {
        paint_detail(viewer, cr, page_index, width_px, rect, view, scale);
    }
}

/// Paints the rendered part of a big page, and asks for a new one when the view has left it.
fn paint_detail(
    viewer: &Rc<Viewer>,
    cr: &cairo::Context,
    page_index: usize,
    width_px: u32,
    (x, y, pw, ph): (f64, f64, f64, f64),
    (view_x1, view_y1, view_x2, view_y2): (f64, f64, f64, f64),
    scale: f64,
) {
    // The page in its own pixels: `width_px` wide, `height_px` tall.
    let height_px = (f64::from(width_px) * ph / pw.max(1.0)).round() as i32;
    let width_px_i = width_px as i32;
    let to_page = |value: f64, origin: f64| ((value - origin) * scale).round() as i32;
    let visible = (
        to_page(view_x1, x).clamp(0, width_px_i),
        to_page(view_y1, y).clamp(0, height_px),
        to_page(view_x2, x).clamp(0, width_px_i),
        to_page(view_y2, y).clamp(0, height_px),
    );
    if visible.2 <= visible.0 || visible.3 <= visible.1 {
        return;
    }
    // Render more than is visible, half a screen on every side, so scrolling a little reuses it.
    let margin_x = ((visible.2 - visible.0) / 2).max(DETAIL_ALIGN_PX * 2);
    let margin_y = ((visible.3 - visible.1) / 2).max(DETAIL_ALIGN_PX * 2);
    let down = |value: i32| value.div_euclid(DETAIL_ALIGN_PX) * DETAIL_ALIGN_PX;
    let up = |value: i32| (value + DETAIL_ALIGN_PX - 1).div_euclid(DETAIL_ALIGN_PX) * DETAIL_ALIGN_PX;
    let left = down((visible.0 - margin_x).max(0));
    let top = down((visible.1 - margin_y).max(0));
    let right = up((visible.2 + margin_x).min(width_px_i)).min(width_px_i);
    let bottom = up((visible.3 + margin_y).min(height_px)).min(height_px);
    let wanted = (left, top, right - left, bottom - top);

    let covers = |detail: &Detail| {
        let (dx, dy, dw, dh) = detail.rect;
        detail.width_px == width_px && dx <= visible.0 && dy <= visible.1 && dx + dw >= visible.2 && dy + dh >= visible.3
    };
    let (shown, fresh) = {
        let state = viewer.state.borrow();
        match state.detail.get(&page_index) {
            Some(detail) if detail.width_px == width_px => (Some((detail.surface.clone(), detail.rect)), covers(detail)),
            _ => (None, false),
        }
    };
    if let Some((surface, (dx, dy, _, _))) = shown {
        let _ = cr.save();
        cr.translate(x + f64::from(dx) / scale, y + f64::from(dy) / scale);
        cr.scale(1.0 / scale, 1.0 / scale);
        let _ = cr.set_source_surface(&surface, 0.0, 0.0);
        let _ = cr.paint();
        let _ = cr.restore();
    }
    if !fresh {
        viewer.request_detail(DetailJob { page_index, width_px, rect: wanted });
    }
}

/// Draws the page grid for the visible region.
fn draw_canvas(viewer: &Rc<Viewer>, cr: &cairo::Context) {
    // Pages drawn while an image was still being processed are drawn again once it is ready.
    {
        let jobs = super::image_processing::completed_jobs();
        let mut state = viewer.state.borrow_mut();
        if state.seen_jobs != jobs {
            state.seen_jobs = jobs;
            let stale: Vec<(usize, u32)> = state.incomplete.drain().collect();
            for key in stale {
                state.cache.remove(&key);
            }
            state.detail.retain(|_, detail| !detail.incomplete);
        }
    }
    // The area around the pages follows the theme; the pages themselves stay white paper.
    if relm4::adw::StyleManager::default().is_dark() {
        cr.set_source_rgb(0.14, 0.14, 0.15);
    } else {
        cr.set_source_rgb(0.90, 0.90, 0.92);
    }
    let _ = cr.paint();
    let scale = f64::from(viewer.paint.scale_factor().max(1));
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
        let x = ((f64::from(viewer.paint.width()) - pw) / 2.0).floor();
        let y = ((f64::from(viewer.paint.height()) - ph) / 2.0).floor();
        let width_px = (((pw * scale) / 8.0).ceil() * 8.0).max(8.0) as u32;
        {
            let mut state = viewer.state.borrow_mut();
            drop_stale_pages(&mut state, width_px);
            state.visible = HashSet::from([page_index]);
        }
        let view = (0.0, 0.0, f64::from(viewer.paint.width()), f64::from(viewer.paint.height()));
        paint_page(viewer, cr, page_index, width_px, (x, y, pw, ph), true, view, scale);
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
    // Drawing is done at the pages' places in the whole grid, shifted so the viewport's corner is the origin.
    cr.translate(-view_x1, -view_y1);
    let view = (view_x1, view_y1, view_x2, view_y2);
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
    {
        let mut state = viewer.state.borrow_mut();
        drop_stale_pages(&mut state, width_px);
    }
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
            paint_page(viewer, cr, page_index, width_px, (x, y, pw, ph), true, view, scale);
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
    {
        let mut state = viewer.state.borrow_mut();
        state.detail.retain(|page, _| visible.contains(page));
        state.visible = visible;
    }
}

/// Size of the minimap grid; everything is the main view's grid scaled by `scale`.
#[derive(Clone, Copy)]
struct MinimapGeometry {
    cell_w: f64,
    cell_h: f64,
    gap: f64,
    total_w: f64,
    total_h: f64,
    /// Minimap pixels per main-view pixel, the same on both axes.
    scale: f64,
}

/// Fits the grid's columns into the minimap pane, keeping the main view's proportions.
fn minimap_geometry(active: &ActivePageSet, zoom: f64, panel_width: f64) -> MinimapGeometry {
    let cols = active.cols as f64;
    let rows = active.rows as f64;
    let page_px = active.page_width * zoom;
    let gap_ratio = PAGE_GAP_PX / page_px.max(1.0);
    let avail = panel_width - MINIMAP_PAD_PX * 2.0;
    let cell_w = (avail / (cols + (cols - 1.0) * gap_ratio)).max(3.0);
    let scale = cell_w / page_px.max(1.0);
    let cell_h = active.page_height * zoom * scale;
    let gap = PAGE_GAP_PX * scale;
    MinimapGeometry {
        cell_w,
        cell_h,
        gap,
        total_w: cols * cell_w + (cols - 1.0) * gap,
        total_h: rows * cell_h + (rows - 1.0) * gap,
        scale,
    }
}

/// Draws the visible part of the minimap with the main view's area outlined.
fn draw_minimap(viewer: &Rc<Viewer>, cr: &cairo::Context, _width: i32, _height: i32) {
    if relm4::adw::StyleManager::default().is_dark() {
        cr.set_source_rgb(0.18, 0.18, 0.19);
    } else {
        cr.set_source_rgb(0.96, 0.96, 0.97);
    }
    let _ = cr.paint();
    let (geometry, focused, rows, cols, count, single, zoom) = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        (
            minimap_geometry(active, state.zoom, state.minimap_width),
            state.focused,
            active.rows,
            active.cols,
            active.cells.len(),
            state.single,
            state.zoom,
        )
    };
    let _ = zoom;
    let g = geometry;
    // Thumbnails are small and need not be sharp: the smallest standard width that covers the cell.
    let thumb_width_px = THUMBNAIL_WIDTHS_PX
        .iter()
        .copied()
        .find(|width| f64::from(*width) >= g.cell_w)
        .unwrap_or(THUMBNAIL_WIDTHS_PX[THUMBNAIL_WIDTHS_PX.len() - 1]);
    viewer.state.borrow_mut().thumbnail_clock += 1;
    let clock = viewer.state.borrow().thumbnail_clock;
    let v = viewer.minimap_scroller.vadjustment();
    let row_pitch = (g.cell_h + g.gap).max(0.5);
    let first_row = (((v.value() - MINIMAP_PAD_PX) / row_pitch).floor().max(0.0) as usize)
        .min(rows.saturating_sub(1));
    let last_row = (((v.value() + v.page_size() - MINIMAP_PAD_PX) / row_pitch)
        .floor()
        .max(0.0) as usize)
        .min(rows.saturating_sub(1));
    for row in first_row..=last_row {
        for col in 0..cols {
            let page_index = row * cols + col;
            if page_index >= count {
                continue;
            }
            let x = MINIMAP_PAD_PX + col as f64 * (g.cell_w + g.gap);
            let y = MINIMAP_PAD_PX + row as f64 * row_pitch;
            cr.set_source_rgb(1.0, 1.0, 1.0);
            cr.rectangle(x, y, g.cell_w, g.cell_h);
            let _ = cr.fill();
            let surface = {
                let mut state = viewer.state.borrow_mut();
                state.thumbnails.get_mut(&(page_index, thumb_width_px)).map(|thumbnail| {
                    thumbnail.last_used = clock;
                    thumbnail.surface.clone()
                })
            };
            match surface {
                Some(surface) => {
                    let _ = cr.save();
                    cr.translate(x, y);
                    let factor = g.cell_w / f64::from(surface.width());
                    cr.scale(factor, factor);
                    let pattern = cairo::SurfacePattern::create(&surface);
                    pattern.set_filter(cairo::Filter::Good);
                    let _ = cr.set_source(&pattern);
                    let _ = cr.paint();
                    let _ = cr.restore();
                }
                None => viewer.request_thumbnail(page_index, thumb_width_px),
            }
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.3);
            cr.set_line_width(0.5);
            cr.rectangle(x, y, g.cell_w, g.cell_h);
            let _ = cr.stroke();
            if (row, col) == focused {
                cr.set_source_rgba(0.20, 0.52, 0.89, 0.25);
                cr.rectangle(x, y, g.cell_w, g.cell_h);
                let _ = cr.fill();
            }
        }
    }
    if single {
        return;
    }
    // The main view's visible area, scaled exactly like the pages so its shape matches.
    let (mx, my) = viewer.margin();
    let h = viewer.scroller.hadjustment();
    let vv = viewer.scroller.vadjustment();
    cr.set_source_rgba(0.20, 0.52, 0.89, 0.18);
    let rect = (
        MINIMAP_PAD_PX + (h.value() - mx) * g.scale,
        MINIMAP_PAD_PX + (vv.value() - my) * g.scale,
        h.page_size() * g.scale,
        vv.page_size() * g.scale,
    );
    cr.rectangle(rect.0, rect.1, rect.2, rect.3);
    let _ = cr.fill_preserve();
    cr.set_source_rgba(0.20, 0.52, 0.89, 0.95);
    cr.set_line_width(1.5);
    let _ = cr.stroke();
}

/// Scrolls the minimap pane so it follows the main view, like a code editor's minimap.
fn sync_minimap_scroll(viewer: &Viewer) {
    let main = viewer.scroller.vadjustment();
    let mini = viewer.minimap_scroller.vadjustment();
    let range = (mini.upper() - mini.page_size()).max(0.0);
    let (single, focused_row, geometry) = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        (state.single, state.focused.0, minimap_geometry(active, state.zoom, state.minimap_width))
    };
    let value = if single {
        let pitch = geometry.cell_h + geometry.gap;
        MINIMAP_PAD_PX + focused_row as f64 * pitch + geometry.cell_h / 2.0 - mini.page_size() / 2.0
    } else {
        let main_range = (main.upper() - main.page_size()).max(1.0);
        range * (main.value() / main_range)
    };
    mini.set_value(value.clamp(0.0, range));
}

/// How the shaded view moves down the minimap panel as the main view scrolls.
struct MinimapTrack {
    /// Where the shaded view's top sits in the panel when the main view is at the very top.
    top_at_start: f64,
    /// How far the top of the shaded view travels from the start to the end of the document.
    length: f64,
    /// Minimap pixels per main-view pixel.
    scale: f64,
}

/// Works out the straight-line path the shaded view takes down the panel.
///
/// The minimap strip scrolls in step with the main view, so the shaded view's place in the panel
/// is a straight line in how far through the document the view is.
fn minimap_track(viewer: &Viewer) -> Option<MinimapTrack> {
    let (geometry, single) = {
        let state = viewer.state.borrow();
        let active = state.active.as_ref()?;
        (minimap_geometry(active, state.zoom, state.minimap_width), state.single)
    };
    if single {
        return None;
    }
    let (_, my) = viewer.margin();
    let v = viewer.scroller.vadjustment();
    let panel_height = viewer.minimap_scroller.vadjustment().page_size();
    let view_height = v.page_size() * geometry.scale;
    let top_at_start = MINIMAP_PAD_PX - my * geometry.scale;
    let length = 2.0 * my * geometry.scale - view_height - 2.0 * MINIMAP_PAD_PX + panel_height;
    // A document that fits the panel has no track; the shaded view then cannot be dragged.
    (length > 1.0).then_some(MinimapTrack { top_at_start, length, scale: geometry.scale })
}

/// Returns the shaded rectangle on the minimap that shows what the main view displays.
fn minimap_view_rect(viewer: &Viewer) -> Option<(f64, f64, f64, f64)> {
    let (geometry, single) = {
        let state = viewer.state.borrow();
        let active = state.active.as_ref()?;
        (minimap_geometry(active, state.zoom, state.minimap_width), state.single)
    };
    if single {
        return None;
    }
    let (mx, my) = viewer.margin();
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    Some((
        MINIMAP_PAD_PX + (h.value() - mx) * geometry.scale,
        MINIMAP_PAD_PX + (v.value() - my) * geometry.scale,
        h.page_size() * geometry.scale,
        v.page_size() * geometry.scale,
    ))
}

/// Moves the main view to the grid position under a minimap point.
fn jump_from_minimap(viewer: &Rc<Viewer>, x: f64, y: f64) {
    let (geometry, rows, cols, single) = {
        let state = viewer.state.borrow();
        let Some(active) = &state.active else { return };
        (minimap_geometry(active, state.zoom, state.minimap_width), active.rows, active.cols, state.single)
    };
    // Position inside the grid in main-view pixels.
    let grid_x = (x - MINIMAP_PAD_PX) / geometry.scale;
    let grid_y = (y - MINIMAP_PAD_PX) / geometry.scale;
    if single {
        let pitch_x = (geometry.cell_w + geometry.gap).max(0.5);
        let pitch_y = (geometry.cell_h + geometry.gap).max(0.5);
        let col = (((x - MINIMAP_PAD_PX) / pitch_x).floor().max(0.0) as usize).min(cols.saturating_sub(1));
        let row = (((y - MINIMAP_PAD_PX) / pitch_y).floor().max(0.0) as usize).min(rows.saturating_sub(1));
        let (cur_row, cur_col) = viewer.state.borrow().focused;
        if (row, col) != (cur_row, cur_col) {
            move_focus(viewer, row as isize - cur_row as isize, col as isize - cur_col as isize);
        }
        return;
    }
    let (mx, my) = viewer.margin();
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    viewer.animate_to(
        (mx + grid_x - h.page_size() / 2.0).clamp(0.0, (h.upper() - h.page_size()).max(0.0)),
        (my + grid_y - v.page_size() / 2.0).clamp(0.0, (v.upper() - v.page_size()).max(0.0)),
        true,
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
        viewer.paint.queue_draw();
        sync_minimap_scroll(viewer);
        viewer.minimap.queue_draw();
        return;
    }
    viewer.suppress_scroll_sync.set(true);
    viewer.update_status();
    viewer.paint.queue_draw();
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

/// The page set that is `delta` places from `active` among `count`, going round at either end; `None`
/// when there is no other page set to go to.
fn cycled_page_set(active: usize, count: usize, delta: isize) -> Option<usize> {
    if count < 2 {
        return None;
    }
    Some((active as isize + delta).rem_euclid(count as isize) as usize)
}

/// Builds the page-set viewer widget.
pub(crate) fn build(config: GridViewerConfig) -> gtk::Widget {
    let root = gtk::Box::new(gtk::Orientation::Vertical, 0);
    root.set_hexpand(true);
    root.set_vexpand(true);

    // Toolbar, all aligned to the left: back, the page-set switcher, then the zoom controls.
    // Zooming only means something in continuous mode, so the zoom buttons follow that.
    let toolbar = gtk::Box::new(gtk::Orientation::Horizontal, 8);
    toolbar.set_margin_start(12);
    toolbar.set_margin_end(12);
    toolbar.set_margin_top(8);
    toolbar.set_margin_bottom(8);
    let back_button = gtk::Button::with_label("‹ Page sets");
    back_button.set_tooltip_text(Some("Show all page sets"));
    let selector_model = gtk::StringList::new(&[]);
    let selector = gtk::DropDown::new(Some(selector_model.clone()), gtk::Expression::NONE);
    selector.set_tooltip_text(Some("Choose the page set to view"));
    // The zoom controls act on the viewer, which does not exist yet; they find it through this.
    let target: Rc<RefCell<std::rc::Weak<Viewer>>> = Rc::new(RefCell::new(std::rc::Weak::new()));
    let act = |action: fn(&Rc<Viewer>)| -> Rc<dyn Fn()> {
        let target = target.clone();
        Rc::new(move || {
            if let Some(viewer) = target.borrow().upgrade() {
                action(&viewer);
            }
        })
    };
    let zoom_bar = ZoomBar::new(
        ZoomActions {
            zoom_in: act(|viewer| viewer.user_zoom_by(ZOOM_STEP)),
            zoom_out: act(|viewer| viewer.user_zoom_by(1.0 / ZOOM_STEP)),
            actual: act(Viewer::choose_actual_zoom),
            fit: act(Viewer::refit),
            custom: {
                let target = target.clone();
                Rc::new(move |percent| {
                    if let Some(viewer) = target.borrow().upgrade() {
                        viewer.set_zoom_at(percent / 100.0, None);
                        viewer.zoom_bar.set_mode(ZoomMode::Custom);
                    }
                })
            },
            current_percent: {
                let target = target.clone();
                Rc::new(move || target.borrow().upgrade().map_or(100.0, |viewer| viewer.state.borrow().zoom * 100.0))
            },
            range: (MIN_ZOOM * 100.0, MAX_ZOOM * 100.0),
        },
        ZoomMode::Fit,
    );
    toolbar.append(&back_button);
    toolbar.append(&selector);
    toolbar.append(&gtk::Separator::new(gtk::Orientation::Vertical));
    toolbar.append(zoom_bar.widget());
    crate::ui::toolbar_dividers::keep_dividers_single(&toolbar);
    root.append(&toolbar);
    root.append(&gtk::Separator::new(gtk::Orientation::Horizontal));

    let canvas = gtk::DrawingArea::new();
    canvas.set_focusable(true);
    canvas.set_hexpand(true);
    canvas.set_vexpand(true);
    // The pages are drawn here, at the size of the viewport. The scroller sits on top of it and
    // only provides the scroll range and the input, so the grid can be far larger than anything
    // that can be drawn on one surface.
    let paint = gtk::DrawingArea::new();
    paint.set_hexpand(true);
    paint.set_vexpand(true);
    paint.set_can_target(false);
    let scroller = gtk::ScrolledWindow::new();
    scroller.set_hexpand(true);
    scroller.set_vexpand(true);
    scroller.set_kinetic_scrolling(true);
    scroller.set_child(Some(&canvas));
    let minimap = gtk::DrawingArea::new();
    minimap.set_halign(gtk::Align::Start);
    minimap.set_valign(gtk::Align::Start);
    let minimap_scroller = gtk::ScrolledWindow::new();
    minimap_scroller.set_policy(gtk::PolicyType::Automatic, gtk::PolicyType::Automatic);
    minimap_scroller.set_kinetic_scrolling(false);
    minimap_scroller.set_vexpand(true);
    minimap_scroller.set_size_request(MINIMAP_WIDTH_PX as i32, -1);
    minimap_scroller.set_child(Some(&minimap));
    let minimap_pane = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    minimap_pane.append(&minimap_scroller);
    let body = gtk::Box::new(gtk::Orientation::Horizontal, 0);
    body.set_vexpand(true);
    let overlay = gtk::Overlay::new();
    overlay.set_hexpand(true);
    overlay.set_vexpand(true);
    overlay.set_child(Some(&paint));
    overlay.add_overlay(&scroller);
    // The minimap panel can be widened by dragging its divider; it keeps at least its width.
    minimap_scroller.set_hexpand(true);
    body.append(&crate::ui::workspace::split_panel::split_with_side_panel(
        "viewer-minimap",
        &overlay,
        &minimap_pane,
        true,
    ));
    root.append(&body);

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
            minimap_width: MINIMAP_WIDTH_PX,
            active_index: initial_index,
            active: None,
            zoom: 1.0,
            focused: (0, 0),
            cache: HashMap::new(),
            incomplete: HashSet::new(),
            seen_jobs: 0,
            in_flight_pages: HashMap::new(),
            detail: HashMap::new(),
            in_flight_details: HashMap::new(),
            collecting: false,
            pool: RenderPool::new(raster_worker_factory()),
            generation: 0,
            animation: None,
            fitted: false,
            user_zoomed: false,
            pointer: None,
            pending_scroll: None,
            scroll_scheduled: false,
            zoom_settle: None,
            pinch_active: false,
            restoring: None,
            restore_settle: None,
            last_fit: 0.0,
            single: false,
            visible: HashSet::new(),
            thumbnails: HashMap::new(),
            in_flight_thumbnails: HashMap::new(),
            thumbnail_clock: 0,
        }),
        config,
        scroller: scroller.clone(),
        canvas: canvas.clone(),
        paint: paint.clone(),
        minimap: minimap.clone(),
        minimap_scroller: minimap_scroller.clone(),
        minimap_pane: minimap_pane.clone(),
        zoom_bar: zoom_bar.clone(),
        status_label,
        selector: selector.clone(),
        selector_model,
        suppress_scroll_sync: Cell::new(false),
        updating_selector: Cell::new(false),
    });

    *target.borrow_mut() = Rc::downgrade(&viewer);
    OPEN_VIEWER.with(|open| *open.borrow_mut() = Rc::downgrade(&viewer));
    {
        // The minimap fits the width of its panel, so dragging the divider redraws it.
        let weak = Rc::downgrade(&viewer);
        let last_width = Cell::new(MINIMAP_WIDTH_PX);
        viewer.minimap_scroller.add_tick_callback(move |scroller, _| {
            let width = f64::from(scroller.width());
            if width > 1.0 && (width - last_width.get()).abs() > 0.5 {
                last_width.set(width);
                match weak.upgrade() {
                    Some(viewer) => {
                        viewer.state.borrow_mut().minimap_width = width;
                        viewer.update_canvas_size();
                    }
                    None => return gtk::glib::ControlFlow::Break,
                }
            }
            gtk::glib::ControlFlow::Continue
        });
    }
    {
        let viewer = viewer.clone();
        paint.set_draw_func(move |_, cr, _, _| draw_canvas(&viewer, cr));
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
                if viewer.state.borrow().restoring.is_some() {
                    viewer.put_back_place();
                    return;
                }
                let (refit, single) = {
                    let state = viewer.state.borrow();
                    (!state.user_zoomed, state.single)
                };
                if single {
                    viewer.update_canvas_size();
                } else if refit {
                    viewer.refit();
                } else {
                    // A zoom the user chose stays as it is when the window changes size.
                    viewer.update_canvas_size();
                }
            }
        });
    }
    {
        let viewer = viewer.clone();
        minimap_scroller
            .vadjustment()
            .connect_value_changed(move |_| viewer.minimap.queue_draw());
    }
    for adjustment in [scroller.hadjustment(), scroller.vadjustment()] {
        let viewer = viewer.clone();
        adjustment.connect_value_changed(move |_| {
            // The pages are drawn outside the scroller, so scrolling has to redraw them itself.
            viewer.paint.queue_draw();
            viewer.sync_focus_from_scroll();
            sync_minimap_scroll(&viewer);
        });
    }
    {
        let viewer = viewer.clone();
        selector.connect_selected_notify(move |selector| {
            if viewer.updating_selector.get() {
                return;
            }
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
                viewer.minimap_pane.set_visible(options.minimap);
                let canvas = viewer.canvas.clone();
                glib::idle_add_local_once(move || {
                    crate::ui::focus::take_keyboard_if_free(canvas.upcast_ref());
                });
                if viewer.state.borrow().single != options.single {
                    viewer.set_single(options.single);
                }
            }
        });
        APPLY_OPTIONS.with(|slot| *slot.borrow_mut() = Some(apply.clone()));
        apply(view_options());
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

    // Keyboard: arrows jump between pages, +/- zoom, 0 returns to 100%.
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
                Key::plus | Key::equal | Key::KP_Add => viewer.user_zoom_by(ZOOM_STEP),
                Key::minus | Key::KP_Subtract => viewer.user_zoom_by(1.0 / ZOOM_STEP),
                Key::_0 => viewer.choose_actual_zoom(),
                _ => return glib::Propagation::Proceed,
            }
            glib::Propagation::Stop
        });
    }
    canvas.add_controller(keys);

    // Ctrl + wheel zooms; a plain wheel scrolls.
    // These run on the container, before the scroller's own wheel handling can swallow the event.
    let wheel = gtk::EventControllerScroll::new(gtk::EventControllerScrollFlags::VERTICAL);
    wheel.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let viewer = viewer.clone();
        wheel.connect_scroll(move |controller, _, dy| {
            if viewer.state.borrow().single {
                step_page(&viewer, if dy > 0.0 { 1 } else { -1 });
                return glib::Propagation::Stop;
            }
            if controller
                .current_event_state()
                .contains(crate::platform::primary_modifier())
            {
                viewer.user_zoom_by(if dy < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP });
                glib::Propagation::Stop
            } else {
                glib::Propagation::Proceed
            }
        });
    }
    overlay.add_controller(wheel);

    // Pinching on a touchpad or touchscreen zooms around the point between the fingers.
    let pinch = gtk::GestureZoom::new();
    pinch.set_propagation_phase(gtk::PropagationPhase::Capture);
    let pinch_start_zoom = Rc::new(Cell::new(1.0_f64));
    {
        let viewer = viewer.clone();
        let pinch_start_zoom = pinch_start_zoom.clone();
        pinch.connect_begin(move |_, _| {
            viewer.state.borrow_mut().pinch_active = true;
            pinch_start_zoom.set(viewer.state.borrow().zoom);
        });
    }
    {
        // The pinch is over: only now does the quiet period start.
        let viewer = viewer.clone();
        pinch.connect_end(move |_, _| {
            viewer.state.borrow_mut().pinch_active = false;
            viewer.begin_zoom();
        });
    }
    {
        let viewer = viewer.clone();
        pinch.connect_scale_changed(move |gesture, scale| {
            if viewer.state.borrow().single {
                return;
            }
            let anchor = crate::ui::workspace::table::pinch_anchor(gesture, viewer.state.borrow().pointer);
            viewer.user_zoom_at(pinch_start_zoom.get() * scale, anchor);
        });
    }
    overlay.add_controller(pinch);

    // Remember the pointer so zooming can stay anchored on it.
    let motion = gtk::EventControllerMotion::new();
    motion.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let viewer = viewer.clone();
        motion.connect_motion(move |_, x, y| viewer.state.borrow_mut().pointer = Some((x, y)));
    }
    {
        let viewer = viewer.clone();
        motion.connect_leave(move |_| viewer.state.borrow_mut().pointer = None);
    }
    overlay.add_controller(motion);

    // Minimap: pressing outside the shaded view jumps there once and then does nothing more;
    // pressing inside it drags the view around. Releasing never moves anything.
    let drag = gtk::GestureDrag::new();
    // The gesture is on the panel, which does not scroll, so the pointer's position stays put
    // while the strip scrolls under it. On the strip itself the position would change as the
    // strip moves, and a held, still mouse would make the view jump back and forth.
    // Set while the view is being dragged: where the shaded view sat in the panel, and the
    // horizontal scroll position, when the press began.
    let panning: Rc<Cell<Option<(f64, f64)>>> = Rc::new(Cell::new(None));
    {
        let viewer = viewer.clone();
        let panning = panning.clone();
        drag.connect_drag_begin(move |_, x, y| {
            panning.set(None);
            let strip_scroll = viewer.minimap_scroller.vadjustment().value();
            // The same point on the strip, whose coordinates the shaded view is drawn in.
            let (strip_x, strip_y) = (x + viewer.minimap_scroller.hadjustment().value(), y + strip_scroll);
            let rect = minimap_view_rect(&viewer);
            let inside = rect.is_some_and(|(left, top, width, height)| {
                strip_x >= left && strip_x <= left + width && strip_y >= top && strip_y <= top + height
            });
            if let (true, Some((_, top, _, _))) = (inside, rect) {
                panning.set(Some((top - strip_scroll, viewer.scroller.hadjustment().value())));
            } else {
                jump_from_minimap(&viewer, strip_x, strip_y);
            }
        });
    }
    {
        let viewer = viewer.clone();
        let panning = panning.clone();
        drag.connect_drag_update(move |_, dx, dy| {
            let Some((start_top, start_h)) = panning.get() else { return };
            let Some(track) = minimap_track(&viewer) else { return };
            // The shaded view follows the mouse down the panel. Its place along the panel is how
            // far through the document the main view is, so the whole document can be crossed
            // in one drag however many pages it has.
            let fraction = ((start_top + dy - track.top_at_start) / track.length).clamp(0.0, 1.0);
            let v = viewer.scroller.vadjustment();
            v.set_value(fraction * (v.upper() - v.page_size()).max(0.0));
            let h = viewer.scroller.hadjustment();
            h.set_value((start_h + dx / track.scale).clamp(0.0, (h.upper() - h.page_size()).max(0.0)));
        });
    }
    {
        let panning = panning.clone();
        drag.connect_drag_end(move |_, _, _| panning.set(None));
    }
    minimap_scroller.add_controller(drag);

    {
        let viewer = Rc::downgrade(&viewer);
        WHEEL_ZOOM.with(|slot| {
            *slot.borrow_mut() = Some(Rc::new(move |delta_y| {
                let Some(viewer) = viewer.upgrade() else { return false };
                // A viewer that is no longer on screen leaves the wheel to the application.
                if !viewer.paint.is_mapped() {
                    return false;
                }
                viewer.user_zoom_by(if delta_y < 0.0 { ZOOM_STEP } else { 1.0 / ZOOM_STEP });
                true
            }));
        });
    }
    let initial_place = viewer.config.initial_place.clone();
    viewer.show_page_set_at(initial_index, initial_place);
    viewer.refresh_pills();
    // Ctrl+Page Up and Ctrl+Page Down go to the previous and next page set, and wrap round at the ends. It
    // is caught on the way down so it works wherever the focus is, and before the plain Page Up and Page
    // Down that step between pages can take the key.
    let page_set_keys = gtk::EventControllerKey::new();
    page_set_keys.set_propagation_phase(gtk::PropagationPhase::Capture);
    {
        let viewer = viewer.clone();
        page_set_keys.connect_key_pressed(move |_, key, _, state| {
            use gtk::gdk::{Key, ModifierType};
            let modifiers = state & gtk::accelerator_get_default_mod_mask();
            if modifiers != ModifierType::CONTROL_MASK {
                return glib::Propagation::Proceed;
            }
            let delta = match key {
                Key::Page_Up => -1,
                Key::Page_Down => 1,
                _ => return glib::Propagation::Proceed,
            };
            let count = viewer.config.page_sets.borrow().len();
            let active = viewer.state.borrow().active_index;
            if let Some(next) = cycled_page_set(active, count, delta) {
                viewer.show_page_set(next);
            }
            glib::Propagation::Stop
        });
    }
    root.add_controller(page_set_keys);
    // Keep the viewer alive as long as the root widget exists.
    unsafe {
        root.set_data("grid-viewer", viewer.clone());
    }
    let first_focus = canvas.clone();
    glib::idle_add_local_once(move || {
        crate::ui::focus::take_keyboard_if_free(first_focus.upcast_ref());
    });
    root.upcast()
}

#[cfg(test)]
mod place_tests {
    use super::Axis;

    fn axis(page: f64, count: usize) -> Axis {
        Axis { margin: 72.0, page, count, viewport: 600.0 }
    }

    #[test]
    fn a_place_survives_a_rebuild_of_the_same_pages_exactly() {
        let down = axis(1000.0, 9);
        for scroll in [0.0, 417.0, 3210.5, 8000.0] {
            let share = down.share_at(3, scroll);
            assert!((down.scroll_to(3, share) - scroll).abs() < 1e-6, "{scroll}");
        }
    }

    #[test]
    fn a_place_follows_its_page_when_pages_are_added_or_change_size() {
        let share = axis(1000.0, 5).share_at(2, axis(1000.0, 5).scroll_to(2, 0.25));
        assert!((share - 0.25).abs() < 1e-9);
        // More pages after it do not move it, and a page of another size has the same share of it in the middle.
        assert_eq!(axis(1000.0, 5).scroll_to(2, share), axis(1000.0, 50).scroll_to(2, share));
        assert!((axis(700.0, 5).share_at(2, axis(700.0, 5).scroll_to(2, share)) - 0.25).abs() < 1e-9);
    }

    #[test]
    fn a_place_that_no_longer_exists_becomes_the_nearest_that_does() {
        let short = axis(1000.0, 2);
        let end = short.content() - short.viewport;
        assert_eq!(short.scroll_to(1, 3.0), end);
        assert_eq!(short.scroll_to(0, -2.0), 0.0);
        assert_eq!(axis(100.0, 1).scroll_to(0, 0.9), 0.0, "everything fits");
    }
}

#[cfg(test)]
mod cache_tests {
    use super::*;

    #[test]
    fn cycling_page_sets_goes_round_at_both_ends_and_stays_put_with_one() {
        assert_eq!(cycled_page_set(0, 3, 1), Some(1));
        assert_eq!(cycled_page_set(2, 3, 1), Some(0), "past the last is the first");
        assert_eq!(cycled_page_set(0, 3, -1), Some(2), "before the first is the last");
        assert_eq!(cycled_page_set(1, 3, -1), Some(0));
        assert_eq!(cycled_page_set(0, 1, 1), None);
        assert_eq!(cycled_page_set(0, 0, 1), None);
    }

    fn surface(width: i32, height: i32) -> cairo::ImageSurface {
        cairo::ImageSurface::create(cairo::Format::ARgb32, width, height).expect("surface should be created")
    }

    #[test]
    fn trimming_keeps_pages_on_screen_and_drops_the_largest_others_first() {
        let mut cache = HashMap::new();
        // Page 1 is in the main view, page 2 is a minimap thumbnail, pages 3 and 4 are off screen.
        cache.insert((1, 1000), surface(100, 100));
        cache.insert((2, 80), surface(10, 10));
        cache.insert((3, 80), surface(10, 10));
        cache.insert((4, 1000), surface(100, 100));
        let mut incomplete = HashSet::from([(4, 1000)]);
        let keep = HashSet::from([1, 2]);

        // Room for the two big and two small ones minus the big off-screen one.
        trim_surfaces(&mut cache, &mut incomplete, &keep, 100 * 100 * 4 + 2 * 10 * 10 * 4);

        assert!(cache.contains_key(&(1, 1000)));
        assert!(cache.contains_key(&(2, 80)));
        assert!(cache.contains_key(&(3, 80)), "the small off-screen thumbnail fits and stays");
        assert!(!cache.contains_key(&(4, 1000)));
        assert!(!incomplete.contains(&(4, 1000)));
    }

    #[test]
    fn trimming_never_drops_pages_on_screen_even_over_budget() {
        let mut cache = HashMap::new();
        for page in 0..50 {
            cache.insert((page, 80), surface(10, 10));
        }
        let keep: HashSet<usize> = (0..50).collect();
        trim_surfaces(&mut cache, &mut HashSet::new(), &keep, 1);
        assert_eq!(cache.len(), 50);
    }

    #[test]
    fn thumbnails_used_longest_ago_go_first_and_current_ones_stay() {
        let mut thumbnails = HashMap::new();
        for page in 0..20usize {
            // Pages 0..10 were used by paint 1, pages 10..15 by paint 2, pages 15..20 by paint 3.
            let last_used = if page < 10 { 1 } else if page < 15 { 2 } else { 3 };
            thumbnails.insert((page, 64), Thumbnail { surface: surface(4, 4), last_used });
        }
        trim_thumbnail_map(&mut thumbnails, 3, 10);
        assert!(thumbnails.len() <= 10);
        assert!((15..20).all(|page| thumbnails.contains_key(&(page, 64))), "the latest paint's thumbnails stay");
        assert!((0..10).all(|page| !thumbnails.contains_key(&(page, 64))), "the oldest are dropped first");
    }
}
