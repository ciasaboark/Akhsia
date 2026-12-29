//! Page-set viewer: the rendered pages of every page set in one zoomable, continuous list with a minimap.
//!
//! One page is centered with an edge of its neighbors visible. The user can
//! scroll smoothly, jump page to page with the arrow keys, zoom, and click the
//! minimap to move around. The active page set is the one with the page nearest
//! the middle of the view. `page_stack` works out where the pages go.

use crate::ui::workspace::zoom_bar::{ZoomActions, ZoomBar, ZoomMode};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use relm4::gtk;
use relm4::gtk::cairo;
use relm4::gtk::glib;
use relm4::gtk::prelude::*;

use crate::render_pool::{OutputTarget, Priority, RenderPool, Submission};
use crate::state::{PageLayoutV1, ReportAssetsV1, ReportAttachmentsV1};
use crate::ui::workspace::page_layout::renderer::raster_worker::{RasterOutput, RasterTask, raster_worker_factory};
use crate::ui::workspace::page_layout::common::layout_adapter::{
    PageSetSummary, objects_with_database_labels, plan_queries_for_page_sets,
};
use crate::ui::workspace::page_layout::common::query_table::{ColumnFit, paginate_query_table_columns_fit};
use crate::ui::workspace::page_layout::renderer::cairo_draw::PageBitmapV1;
use crate::ui::workspace::page_layout::renderer::page_stack::{
    HEADING_PX, PAGE_GAP_PX, PageSetGrid, PageSpot, Rect, SET_GAP_PX, StackLayout, moved, page_set_grids, spot_of,
};
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPageV1, PageRenderPlanV1, derive_page_render_plan};

/// Memory the rendered page bitmaps and thumbnails may use before old ones are dropped.
const CACHE_BYTE_BUDGET: usize = 256 * 1024 * 1024;

/// The most workers that draw pages. Drawing text is done by one of them at a time, so more would only wait.
const PAGE_WORKERS: usize = 4;

/// Widths, in pixels, that minimap thumbnails are rendered at. Each thumbnail uses the smallest
/// one that is wide enough, so a change of zoom reuses the thumbnails already made.
const THUMBNAIL_WIDTHS_PX: [u32; 6] = [48, 64, 96, 128, 192, 256];
/// Most thumbnails kept; the least recently drawn ones go first when there are more.
const THUMBNAIL_LIMIT: usize = 3000;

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
/// How long a minimap thumbnail takes to change from bars to the page itself.
const THUMBNAIL_FADE_SECONDS: f64 = 0.2;
/// Width of the minimap pane.
const MINIMAP_WIDTH_PX: f64 = 150.0;
/// Space around the minimap grid.
const MINIMAP_PAD_PX: f64 = 8.0;
/// Width of the drop-down's button beside its label.
const SELECTOR_PADDING_PX: i32 = 46;
/// The drop-down is kept at one width up to this; it grows for a longer name while that page set is the active one.
const MAX_SELECTOR_PX: i32 = 380;
/// A page set's heading may be this wide even when its pages are narrower.
const MIN_HEADING_PX: f64 = 240.0;
/// An animated scroll covers at most this many times the height of the viewport.
const MAX_ANIMATED_VIEWPORTS: f64 = 2.0;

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

/// The pages of every page set of the report.
struct Pages {
    plan: Arc<PageRenderPlanV1>,
    sets: Vec<PageSetGrid>,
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
    /// Made from the page as it was drawn for the main view, and not with bars in place of its text.
    from_page: bool,
    last_used: u64,
    /// The thumbnail this one takes the place of, and when it did, until the change from one to the other is over.
    replaces: Option<(cairo::ImageSurface, Instant)>,
}

impl Thumbnail {
    /// Whether this still does for a minimap that shows the page `width_px` wide. A copy of the drawn page always does.
    fn serves(&self, width_px: u32) -> bool {
        self.from_page || self.surface.width() == width_px as i32
    }

    /// The thumbnail to fade out at `now`, and how far this one has come in, from 0 to 1. Nothing once it is all there.
    fn fading(&mut self, now: Instant) -> Option<(cairo::ImageSurface, f64)> {
        let (old, since) = self.replaces.as_ref()?;
        let shown = now.saturating_duration_since(*since).as_secs_f64() / THUMBNAIL_FADE_SECONDS;
        if shown < 1.0 {
            return Some((old.clone(), shown));
        }
        self.replaces = None;
        None
    }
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
    pages: Option<Pages>,
    zoom: f64,
    /// The page the user is at. Its page set is the active one.
    focused: PageSpot,
    cache: HashMap<(usize, u32), cairo::ImageSurface>,
    /// Cached bitmaps drawn while an image was still being processed; redone once it finishes.
    incomplete: HashSet<(usize, u32)>,
    /// The finished-image job count the cache was last checked against.
    seen_jobs: u64,
    /// Whole-page renders on their way from the pool.
    in_flight_pages: HashSet<(usize, u32)>,
    /// Rendered parts of big pages, one per page.
    detail: HashMap<usize, Detail>,
    /// Parts of big pages on their way from the pool, one per page.
    in_flight_details: HashMap<usize, DetailJob>,
    /// Whether finished renders are being collected on a timer.
    collecting: bool,
    /// The workers that draw pages, shared with nothing else.
    pool: RenderPool<RasterTask, RasterOutput>,
    /// The scroll on its way to a page or place. Until it arrives, scrolling does not change the active page.
    animation: Option<glib::SourceId>,
    /// Set once the user zooms, so resizes stop re-fitting the page.
    user_zoomed: bool,
    /// Fit zoom at the last viewport size, so resizes can scale the user's zoom.
    last_fit: f64,
    /// Show one page at a time, zoomed to fit.
    single: bool,
    /// Pages drawn by the last canvas paint; these are kept when the cache is trimmed.
    visible: HashSet<usize>,
    /// Minimap thumbnails, one per page, kept apart from the page bitmaps so the two never push each other out.
    thumbnails: HashMap<usize, Thumbnail>,
    in_flight_thumbnails: HashSet<(usize, u32)>,
    /// The width thumbnails are made at for the size the minimap shows each page set's pages at.
    thumbnail_widths: Vec<u32>,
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

/// Takes the renders of pages that are not wanted any more out of the queue, so that what the user is looking at does not
/// wait for what was scrolled past. `wanted` gives how soon a page is needed, the width it is shown at, and the width of
/// the bitmap that stands for the whole of it; nothing for a page that is not needed.
fn revise_pages(state: &mut ViewerState, wanted: impl Fn(usize) -> Option<(Priority, (u32, u32))>) {
    let details = &state.in_flight_details;
    let dropped = state.pool.revise(|task, priority| match task {
        RasterTask::Page { page_index, width_px, .. } => {
            wanted(*page_index).filter(|(_, (_, whole))| whole == width_px).map(|(priority, _)| priority)
        }
        // Only the part of a page that was asked for last is worth drawing.
        RasterTask::Detail { page_index, width_px, rect, .. } => wanted(*page_index)
            .filter(|(_, (shown, _))| shown == width_px && details.get(page_index).is_some_and(|job| job.rect == *rect))
            .map(|(priority, _)| priority),
        RasterTask::Thumbnail { .. } => Some(priority),
    });
    for task in dropped {
        match task {
            RasterTask::Page { page_index, width_px, .. } => {
                state.in_flight_pages.remove(&(page_index, width_px));
            }
            RasterTask::Detail { page_index, width_px, rect, .. } => {
                let job = DetailJob { page_index, width_px, rect };
                if state.in_flight_details.get(&page_index) == Some(&job) {
                    state.in_flight_details.remove(&page_index);
                }
            }
            RasterTask::Thumbnail { .. } => {}
        }
    }
}

/// Takes the thumbnails that the minimap does not show now out of the queue.
fn revise_thumbnails(state: &mut ViewerState, shown: &HashSet<(usize, u32)>) {
    let dropped = state.pool.revise(|task, priority| match task {
        RasterTask::Thumbnail { page_index, width_px, .. } if !shown.contains(&(*page_index, *width_px)) => None,
        _ => Some(priority),
    });
    for task in dropped {
        if let RasterTask::Thumbnail { page_index, width_px, .. } = task {
            state.in_flight_thumbnails.remove(&(page_index, width_px));
        }
    }
}

/// The width in pixels to draw a page at, and the width of the bitmap that stands for the whole of it, which is smaller
/// for a page too big to render whole.
fn render_widths(page: (f64, f64), zoom: f64, scale: f64) -> (u32, u32) {
    // Exactly as wide as the page is on the screen, so that its pixels are copied there and not resized at every paint.
    let shown = (page.0 * zoom * scale).round().max(8.0) as u32;
    let big = f64::from(shown) * f64::from(shown) * (page.1 / page.0.max(1.0)) > BIG_PAGE_PX;
    (shown, if big { shown.min(STANDIN_WIDTH_PX) } else { shown })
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

fn trim_thumbnail_map(thumbnails: &mut HashMap<usize, Thumbnail>, clock: u64, limit: usize) {
    if thumbnails.len() <= limit {
        return;
    }
    let mut old: Vec<(usize, u64)> = thumbnails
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

/// Drops surfaces of pages outside `keep`, largest first and then furthest away, until they fit the byte budget.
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
    let (first, last) = (keep.iter().min().copied().unwrap_or(0), keep.iter().max().copied().unwrap_or(0));
    let distance = |page: usize| first.saturating_sub(page).max(page.saturating_sub(last));
    droppable.sort_by_key(|((page, _), size)| std::cmp::Reverse((*size, distance(*page))));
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

/// Builds one render plan for the pages of all page sets, which so share one copy of the report's data and images.
fn build_pages(page_sets: &[PageSetSummary], report_title: &str) -> Option<Pages> {
    let first = page_sets.first()?;
    let mut layout = PageLayoutV1::default();
    let mut assets = ReportAssetsV1::default();
    let mut attachments = ReportAttachmentsV1::default();
    for (index, page_set) in page_sets.iter().enumerate() {
        let mut page = page_set.page.clone();
        page.setup.get_or_insert_with(|| page_set.setup.clone());
        layout.page_definitions.push(page);
        layout.objects.extend(objects_with_database_labels(&page_set.objects));
        // The page sets of a report normally share these.
        if !page_sets[..index].iter().any(|other| Rc::ptr_eq(&other.assets, &page_set.assets)) {
            assets.images.extend(page_set.assets.borrow().images.clone());
        }
        if !page_sets[..index].iter().any(|other| Rc::ptr_eq(&other.attachments, &page_set.attachments)) {
            attachments.attachments.extend(page_set.attachments.borrow().attachments.clone());
        }
    }
    let (query_names, query_results) = plan_queries_for_page_sets(page_sets);
    let results: Vec<Option<&crate::state::QueryResult>> = query_results.iter().map(Option::as_deref).collect();
    let plan = derive_page_render_plan(
        report_title,
        &query_names,
        &layout,
        &assets,
        &attachments,
        first.report_file_path.as_deref(),
        &results,
    )
    .ok()?;
    let sets = page_set_grids(&plan.pages, columns_of);
    Some(Pages { plan: Arc::new(plan), sets })
}

/// How many pages a page set has side by side: its table's horizontal page count, given its first page.
fn columns_of(page: &PageRenderPageV1) -> usize {
    page.widgets
        .iter()
        .find_map(|widget| match &*widget.source {
            crate::state::PageObjectKindV1::QueryTable(table) => Some(
                paginate_query_table_columns_fit(
                    &table.table.columns,
                    crate::state::length_to_points(widget.bounds.width),
                    ColumnFit::from_table(&table.table),
                )
                .len(),
            ),
            _ => None,
        })
        .unwrap_or(1)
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
    /// The size of the area the pages are seen in.
    fn viewport(&self) -> (f64, f64) {
        let or = |size: i32, fallback: f64| if size > 1 { f64::from(size) } else { fallback };
        (or(self.scroller.width(), 800.0), or(self.scroller.height(), 600.0))
    }

    /// Where the pages are at a zoom level; `None` when there are none.
    fn layout_at(&self, zoom: f64) -> Option<StackLayout> {
        let state = self.state.borrow();
        state.pages.as_ref().map(|pages| StackLayout::new(&pages.sets, zoom, self.viewport()))
    }

    /// Where the pages are now.
    fn layout(&self) -> Option<StackLayout> {
        let zoom = self.state.borrow().zoom;
        self.layout_at(zoom)
    }

    /// Whether the scroller has been given a size, without which there is nowhere to scroll to.
    fn has_size(&self) -> bool {
        self.scroller.hadjustment().page_size() > 1.0 && self.scroller.vadjustment().page_size() > 1.0
    }

    /// Goes to a scroll position at once, without changing the active page.
    fn set_scroll(&self, layout: &StackLayout, (x, y): (f64, f64)) {
        let suppressed = self.suppress_scroll_sync.replace(true);
        for (adjustment, size, value) in
            [(self.scroller.hadjustment(), layout.width, x), (self.scroller.vadjustment(), layout.height, y)]
        {
            // The scroller learns the new size of the pages in its next layout. Told now, it takes the position at
            // once, so the pages are never drawn anywhere else first.
            adjustment.set_upper(size.ceil().max(adjustment.page_size()));
            adjustment.set_value(value);
        }
        self.suppress_scroll_sync.set(suppressed);
    }

    /// The place on the canvas shown in the viewport's corner. After a zoom, the scrollbars only get there a moment later.
    fn scroll_position(&self, state: &ViewerState) -> (f64, f64) {
        state
            .pending_scroll
            .unwrap_or_else(|| (self.scroller.hadjustment().value(), self.scroller.vadjustment().value()))
    }

    /// Where the user is now. While an earlier place is still being put back, that is the answer.
    fn place(&self) -> Option<ViewPlace> {
        if let Some(place) = &self.state.borrow().restoring {
            return Some(place.clone());
        }
        if !self.has_size() {
            return None;
        }
        let layout = self.layout()?;
        let state = self.state.borrow();
        let scroll = self.scroll_position(&state);
        Some(ViewPlace {
            page_set_id: self.config.page_sets.borrow().get(state.focused.set)?.page_id.clone(),
            mode: self.zoom_bar.mode(),
            zoom: state.zoom,
            page: (state.focused.row, state.focused.col),
            // One page at a time has no scroll position, and starts from the middle when scrolling is switched on.
            point: if state.single { (0.5, 0.5) } else { layout.point_at(state.focused, scroll) },
        })
    }

    /// Goes to the place being restored, as near as the pages there are now allow. Does nothing before the viewport
    /// has a size: the place is kept until it does.
    fn put_back_place(self: &Rc<Self>) {
        let Some(place) = self.state.borrow().restoring.clone() else { return };
        if !self.has_size() {
            return;
        }
        let single = self.state.borrow().single;
        let fits = single || place.mode == ZoomMode::Fit;
        let zoom = if fits { self.fit_zoom() } else { place.zoom };
        let page = {
            let mut state = self.state.borrow_mut();
            let set = state.focused.set;
            let Some(grid) = state.pages.as_ref().map(|pages| pages.sets[set]) else { return };
            state.zoom = zoom;
            state.last_fit = if fits { zoom } else { state.last_fit };
            state.user_zoomed = !fits;
            state.focused = PageSpot { set, row: place.page.0.min(grid.rows - 1), col: place.page.1.min(grid.cols - 1) };
            state.focused
        };
        self.zoom_bar.set_mode(if fits { ZoomMode::Fit } else { place.mode });
        self.update_canvas_size();
        if !single && let Some(layout) = self.layout() {
            self.set_scroll(&layout, layout.scroll_to(page, place.point));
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

    /// Resizes the canvas for the current zoom and grid.
    fn update_canvas_size(&self) {
        let Some(layout) = self.layout() else { return };
        let single = self.state.borrow().single;
        let (width, height) = if single { (1.0, 1.0) } else { (layout.width, layout.height) };
        self.canvas.set_content_width(width.ceil() as i32);
        self.canvas.set_content_height(height.ceil() as i32);
        let map = MinimapGeometry::new(&layout, self.state.borrow().minimap_width);
        self.minimap.set_content_width((map.pages.width * map.scale + MINIMAP_PAD_PX * 2.0).ceil() as i32);
        self.minimap.set_content_height((map.pages.height * map.scale + MINIMAP_PAD_PX * 2.0).ceil() as i32);
        self.paint.queue_draw();
        self.minimap.queue_draw();
    }

    /// Updates the status text for the focused page.
    fn update_status(&self) {
        let state = self.state.borrow();
        let Some(pages) = &state.pages else {
            self.status_label.set_text("");
            return;
        };
        let PageSpot { set, row, col } = state.focused;
        let grid = pages.sets[set];
        let index = grid.index(row, col);
        self.status_label.set_text(&format!(
            "Page {}   ·   sheet {} of {}   ·   row {}, column {}",
            pages.plan.pages[index].number_label,
            index - grid.first + 1,
            grid.count,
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

    /// Takes in the renders the pool has finished, and redraws what they are for.
    fn collect_results(self: &Rc<Self>) {
        let outputs = self.state.borrow().pool.take_results();
        if outputs.is_empty() {
            return;
        }
        for output in outputs {
            match output {
                RasterOutput::Page { page_index, width_px, bitmap, overview } => {
                    let key = (page_index, width_px);
                    let incomplete = bitmap.as_ref().is_some_and(|bitmap| bitmap.incomplete);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    state.in_flight_pages.remove(&key);
                    if let Some(surface) = surface {
                        state.cache.insert(key, surface);
                        trim_cache(&mut state);
                        if incomplete {
                            state.incomplete.insert(key);
                        } else {
                            state.incomplete.remove(&key);
                        }
                    }
                    // The page as it is takes the place of the thumbnail with bars.
                    if let Some(surface) = overview.and_then(bitmap_surface) {
                        let last_used = state.thumbnail_clock;
                        let old = state.thumbnails.remove(&page_index).filter(|_| self.minimap.settings().is_gtk_enable_animations());
                        let replaces = old.map(|old| (old.surface, Instant::now()));
                        state.thumbnails.insert(page_index, Thumbnail { surface, from_page: true, last_used, replaces });
                        trim_thumbnails(&mut state);
                    }
                }
                RasterOutput::Detail { page_index, width_px, rect, bitmap } => {
                    let incomplete = bitmap.as_ref().is_some_and(|bitmap| bitmap.incomplete);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    if state
                        .in_flight_details
                        .get(&page_index)
                        .is_some_and(|job| job.width_px == width_px && job.rect == rect)
                    {
                        state.in_flight_details.remove(&page_index);
                    }
                    if let Some(surface) = surface {
                        state.detail.insert(page_index, Detail { width_px, rect, surface, incomplete });
                    }
                }
                RasterOutput::Thumbnail { page_index, width_px, bitmap } => {
                    let key = (page_index, width_px);
                    let surface = bitmap.and_then(bitmap_surface);
                    let mut state = self.state.borrow_mut();
                    state.in_flight_thumbnails.remove(&key);
                    // The page itself may have been drawn in the meantime.
                    let better = state.thumbnails.get(&page_index).is_some_and(|thumbnail| thumbnail.from_page);
                    if let Some(surface) = surface.filter(|_| !better) {
                        let last_used = state.thumbnail_clock;
                        state.thumbnails.insert(page_index, Thumbnail { surface, from_page: false, last_used, replaces: None });
                        trim_thumbnails(&mut state);
                    }
                }
            }
        }
        self.paint.queue_draw();
        self.minimap.queue_draw();
    }

    /// Starts a render of one whole page, unless it is drawn or on its way already. Renders wait while the zoom changes.
    fn request_render(self: &Rc<Self>, page_index: usize, width_px: u32, priority: Priority) {
        if self.zooming() {
            return;
        }
        let key = (page_index, width_px);
        let (plan, overview_px) = {
            let state = self.state.borrow();
            if state.cache.contains_key(&key) || state.in_flight_pages.contains(&key) {
                return;
            }
            let Some(pages) = &state.pages else { return };
            let overview_px = state.thumbnail_widths.get(spot_of(&pages.sets, page_index).set).copied();
            // One is enough, unless the minimap has been made wider since.
            let had = state.thumbnails.get(&page_index).filter(|thumbnail| thumbnail.from_page);
            let wanted = overview_px.filter(|width| had.is_none_or(|had| had.surface.width() < *width as i32));
            (pages.plan.clone(), wanted)
        };
        self.state.borrow_mut().in_flight_pages.insert(key);
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority,
            cancel: None,
            task: RasterTask::Page { plan, page_index, width_px, overview_px },
        });
    }

    /// Starts a render of part of a big page, replacing any part of that page on its way.
    fn request_detail(self: &Rc<Self>, job: DetailJob) {
        if self.zooming() {
            return;
        }
        let plan = {
            let state = self.state.borrow();
            if state.in_flight_details.get(&job.page_index).is_some_and(|queued| *queued == job) {
                return;
            }
            state.pages.as_ref().map(|pages| pages.plan.clone())
        };
        let Some(plan) = plan else { return };
        // One that is still in the queue for another part of the page is taken out at the next paint.
        self.state.borrow_mut().in_flight_details.insert(job.page_index, job.clone());
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority: Priority::Interactive,
            cancel: None,
            task: RasterTask::Detail {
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
        let plan = {
            let state = self.state.borrow();
            if state.in_flight_thumbnails.contains(&key) {
                return;
            }
            state.pages.as_ref().map(|pages| pages.plan.clone())
        };
        let Some(plan) = plan else { return };
        self.state.borrow_mut().in_flight_thumbnails.insert(key);
        self.submit(Submission {
            target: OutputTarget::Raster,
            priority: Priority::Background,
            cancel: None,
            task: RasterTask::Thumbnail { plan, page_index, width_px },
        });
    }

    /// Scrolls so that a page is centered.
    fn scroll_to_page(self: &Rc<Self>, spot: PageSpot, animate: bool) {
        if self.state.borrow().single {
            return;
        }
        if let Some(layout) = self.layout() {
            self.scroll_to(&layout, layout.scroll_to(spot, (0.5, 0.5)), animate, true);
        }
    }

    /// Moves to a scroll position, easing when animated. The active page stays the one it is when `keep_page` is set;
    /// otherwise it becomes the one nearest the middle on arrival. What is passed on the way never becomes active.
    fn scroll_to(self: &Rc<Self>, layout: &StackLayout, (target_x, target_y): (f64, f64), animate: bool, keep_page: bool) {
        self.stop_restoring();
        self.stop_animation();
        if !self.has_size() {
            return;
        }
        let v = self.scroller.vadjustment();
        // Far away, only the last part is animated, so the pages in between are not all drawn on the way.
        let far = v.page_size() * MAX_ANIMATED_VIEWPORTS;
        let start_y = v.value().clamp((target_y - far).max(0.0), target_y + far);
        let start_x = self.scroller.hadjustment().value();
        self.set_scroll(layout, if animate { (start_x, start_y) } else { (target_x, target_y) });
        if !animate {
            return;
        }
        let started = std::time::Instant::now();
        let viewer = self.clone();
        let source = glib::timeout_add_local(Duration::from_millis(16), move || {
            // Progress follows the clock, so a slow frame does not stretch the animation.
            let t = (started.elapsed().as_secs_f64() / SCROLL_ANIMATION_SECONDS).min(1.0);
            let eased = 1.0 - (1.0 - t).powi(3);
            viewer.scroller.hadjustment().set_value(start_x + (target_x - start_x) * eased);
            viewer.scroller.vadjustment().set_value(start_y + (target_y - start_y) * eased);
            if t < 1.0 {
                return glib::ControlFlow::Continue;
            }
            viewer.state.borrow_mut().animation = None;
            if !keep_page {
                viewer.sync_focus_from_scroll();
            }
            glib::ControlFlow::Break
        });
        self.state.borrow_mut().animation = Some(source);
    }

    /// Stops an animated scroll where it is.
    fn stop_animation(&self) {
        let animation = self.state.borrow_mut().animation.take();
        if let Some(animation) = animation {
            animation.remove();
        }
    }

    /// Makes the page nearest the viewport center the active one.
    fn sync_focus_from_scroll(&self) {
        let still = {
            let state = self.state.borrow();
            !state.single && state.animation.is_none() && state.restoring.is_none()
        };
        if self.suppress_scroll_sync.get() || !still {
            return;
        }
        let Some(layout) = self.layout() else { return };
        let h = self.scroller.hadjustment();
        let v = self.scroller.vadjustment();
        let spot = layout.nearest(h.value() + h.page_size() / 2.0, v.value() + v.page_size() / 2.0);
        let from = self.state.borrow().focused;
        if from != spot {
            self.focus(spot);
        }
        if from.set != spot.set {
            // A page set with fewer columns may be out of sight to the left when it is reached.
            let page = layout.page(spot);
            if page.x + page.width < h.value() || page.x > h.value() + h.page_size() {
                self.set_scroll(&layout, (layout.scroll_to(spot, (0.5, 0.5)).0, v.value()));
            }
        }
    }

    /// Makes a page the active one, and its page set the active page set.
    fn focus(&self, spot: PageSpot) {
        let from = std::mem::replace(&mut self.state.borrow_mut().focused, spot);
        if from.set != spot.set {
            self.show_active_page_set();
        }
        self.update_status();
        self.paint.queue_draw();
        self.minimap.queue_draw();
    }

    /// Shows the active page set in the drop-down, and tells the host.
    fn show_active_page_set(&self) {
        self.refresh_selector();
        let active = self.state.borrow().focused.set;
        let id = self.config.page_sets.borrow().get(active).map(|page_set| page_set.page_id.clone());
        if let Some(id) = id {
            (self.config.on_page_set_changed)(id);
        }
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
        self.stop_animation();
        let (anchor_x, anchor_y) = anchor.unwrap_or((h.page_size() / 2.0, v.page_size() / 2.0));
        let (Some(before), Some(after)) = (self.layout_at(old_zoom), self.layout_at(zoom)) else { return };
        let from = self.scroll_position(&self.state.borrow());
        let target = after.keep(&before, from, (anchor_x, anchor_y));
        self.state.borrow_mut().zoom = zoom;
        self.begin_zoom();
        self.suppress_scroll_sync.set(true);
        self.update_canvas_size();
        let scheduled = {
            let mut state = self.state.borrow_mut();
            state.pending_scroll = Some(target);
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

    /// Chooses the zoom at which one page of the active page set fits in the viewport.
    fn fit_zoom(&self) -> f64 {
        let state = self.state.borrow();
        let Some(pages) = &state.pages else { return 1.0 };
        let (page_width, page_height) = pages.sets[state.focused.set].page;
        if state.single {
            let width = f64::from(self.paint.width()).max(200.0) - 24.0;
            let height = f64::from(self.paint.height()).max(200.0) - 24.0;
            return (width / page_width)
                .min(height / page_height)
                .clamp(MIN_ZOOM, 4.0);
        }
        // Leave room for the page set's heading above the page, and as much on the other sides, where it shows an edge
        // of the pages beside and below.
        let width = f64::from(self.scroller.width()).max(400.0) - HEADING_PX * 2.0;
        let height = f64::from(self.scroller.height()).max(300.0) - HEADING_PX * 2.0;
        (width / page_width).min(height / page_height).clamp(MIN_ZOOM, MAX_ZOOM)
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
        self.scroll_to_page(focused, false);
        // Until the new size of the pages is laid out, the scroller may still move to stay within the old one.
        self.suppress_scroll_sync.set(true);
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            let focused = viewer.state.borrow().focused;
            viewer.scroll_to_page(focused, false);
            viewer.suppress_scroll_sync.set(false);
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

    /// Goes to the start of a page set.
    fn show_page_set(self: &Rc<Self>, set: usize) {
        let first = PageSpot { set, row: 0, col: 0 };
        if self.state.borrow().pages.as_ref().is_none_or(|pages| set >= pages.sets.len()) {
            return;
        }
        self.focus(first);
        if self.state.borrow().single {
            self.show_single();
        } else if let Some(layout) = self.layout() {
            self.scroll_to(&layout, layout.start_of(set), true, true);
        }
    }

    /// Shows the active page after a change of it in one-page-at-a-time mode.
    fn show_single(&self) {
        // Every page set has its own fit.
        let zoom = self.fit_zoom();
        self.state.borrow_mut().zoom = zoom;
        self.update_canvas_size();
        sync_minimap_scroll(self);
    }

    /// Fills the viewer with the report's pages, at `place` when that is in the page set `set`, and otherwise at the
    /// start of that page set.
    fn open(self: &Rc<Self>, set: usize, place: Option<ViewPlace>) {
        let page_sets = self.config.page_sets.borrow().clone();
        let pages = build_pages(&page_sets, &self.config.report_title);
        {
            let mut state = self.state.borrow_mut();
            state.pool.set_minimum(usize::from(pages.is_some()));
            state.restoring = place
                .filter(|place| pages.is_some() && page_sets.get(set).is_some_and(|page_set| page_set.page_id == place.page_set_id));
            state.focused = PageSpot { set, row: 0, col: 0 };
            state.pages = pages;
        }
        self.show_active_page_set();
        let zoom = self.fit_zoom();
        self.state.borrow_mut().zoom = zoom;
        self.update_canvas_size();
        self.update_status();
        let viewer = self.clone();
        glib::idle_add_local_once(move || {
            if viewer.state.borrow().restoring.is_some() {
                viewer.put_back_place();
            } else {
                viewer.refit();
            }
        });
    }

    /// Makes the drop-down wide enough for the longest of its labels, so that the controls after it stay where they are
    /// when scrolling changes the page set. Very long names do not count.
    fn keep_selector_width(&self, labels: &[String]) {
        let text = self.selector.create_pango_layout(None);
        let mut font = self.selector.pango_context().font_description().unwrap_or_default();
        font.set_weight(gtk::pango::Weight::Bold);
        text.set_font_description(Some(&font));
        let widest = labels
            .iter()
            .map(|label| {
                text.set_text(label);
                text.pixel_size().0 + SELECTOR_PADDING_PX
            })
            .filter(|width| *width <= MAX_SELECTOR_PX)
            .max();
        self.selector.set_size_request(widest.unwrap_or(-1), -1);
    }

    /// Brings the page-set drop-down up to date.
    fn refresh_selector(&self) {
        let active_index = self.state.borrow().focused.set;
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
            self.keep_selector_width(&labels);
        }
        if self.selector.selected() != active_index as u32 {
            self.selector.set_selected(active_index as u32);
        }
        self.updating_selector.set(false);
    }
}

/// Wraps a rendered bitmap in a surface scaled to its logical size.
pub(super) fn bitmap_surface(bitmap: PageBitmapV1) -> Option<cairo::ImageSurface> {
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
    (width_px, whole_width): (u32, u32),
    rect: (f64, f64, f64, f64),
    view: (f64, f64, f64, f64),
    scale: f64,
) {
    let (x, y, pw, ph) = rect;
    cr.set_source_rgba(0.0, 0.0, 0.0, 0.16);
    cr.rectangle(x + 3.0, y + 3.0, pw, ph);
    let _ = cr.fill();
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
        // The page is on whole pixels of the screen, so its own pixels are copied there as they are.
        Some(surface) if surface.width() == width_px as i32 => {
            let _ = cr.save();
            cr.translate(x, y);
            cr.scale(1.0 / scale, 1.0 / scale);
            let pattern = cairo::SurfacePattern::create(&surface);
            pattern.set_filter(cairo::Filter::Nearest);
            let _ = cr.set_source(&pattern);
            let _ = cr.paint();
            let _ = cr.restore();
        }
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
        viewer.request_render(page_index, whole_width, Priority::Interactive);
    }
    if whole_width != width_px {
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

/// The place on whole pixels of the screen nearest to `value`, with `scale` pixels to a unit.
fn snapped(value: f64, scale: f64) -> f64 {
    (value * scale).round() / scale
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
        let (page_index, page) = {
            let mut state = viewer.state.borrow_mut();
            state.zoom = zoom;
            let PageSpot { set, row, col } = state.focused;
            let Some(grid) = state.pages.as_ref().map(|pages| pages.sets[set]) else { return };
            (grid.index(row, col), grid.page)
        };
        let (pw, ph) = (page.0 * zoom, page.1 * zoom);
        let x = ((f64::from(viewer.paint.width()) - pw) / 2.0).floor();
        let y = ((f64::from(viewer.paint.height()) - ph) / 2.0).floor();
        let widths = render_widths(page, zoom, scale);
        let (pw, ph) = (snapped(pw, scale), snapped(ph, scale));
        {
            let mut state = viewer.state.borrow_mut();
            revise_pages(&mut state, |page| (page == page_index).then_some((Priority::Interactive, widths)));
            state.visible = HashSet::from([page_index]);
        }
        let view = (0.0, 0.0, f64::from(viewer.paint.width()), f64::from(viewer.paint.height()));
        paint_page(viewer, cr, page_index, widths, (x, y, pw, ph), view, scale);
        cr.set_source_rgba(0.20, 0.52, 0.89, 0.9);
        cr.set_line_width(1.5);
        cr.rectangle(x, y, pw, ph);
        let _ = cr.stroke();
        return;
    }
    // GTK does not clip a scrolled drawing area to the viewport, so use the scroll position.
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    // Everything is drawn on whole pixels of the screen, where the pixels of a page can be copied to as they are.
    let (x, y) = viewer.scroll_position(&viewer.state.borrow());
    let area = Rect { x: snapped(x, scale), y: snapped(y, scale), width: h.page_size(), height: v.page_size() };
    // Drawing is done at the pages' places on the whole canvas, shifted so the viewport's corner is the origin.
    cr.translate(-area.x, -area.y);
    let view = (area.x, area.y, area.x + area.width, area.y + area.height);
    let Some(layout) = viewer.layout() else { return };
    let (zoom, focused, sets) = {
        let state = viewer.state.borrow();
        let Some(pages) = &state.pages else { return };
        (state.zoom, state.focused, pages.sets.clone())
    };
    let index_of = |spot: PageSpot| sets[spot.set].index(spot.row, spot.col);
    let widths: Vec<(u32, u32)> = sets.iter().map(|grid| render_widths(grid.page, zoom, scale)).collect();
    let in_view = layout.pages_in(area);
    let mut visible: HashSet<usize> = in_view.iter().map(|spot| index_of(*spot)).collect();
    // The ring of pages around the viewport is drawn ahead of time, so scrolling finds them ready.
    let next = layout.page(focused);
    let (beside, below) = (next.width + PAGE_GAP_PX, next.height + SET_GAP_PX);
    let ring = Rect {
        x: area.x - beside,
        y: area.y - below,
        width: area.width + beside * 2.0,
        height: area.height + below * 2.0,
    };
    let around: Vec<(usize, u32)> = layout
        .pages_in(ring)
        .into_iter()
        .map(|spot| (index_of(spot), widths[spot.set].1))
        .filter(|(page, _)| !visible.contains(page))
        .collect();
    let nearby: HashSet<usize> = around.iter().map(|(page, _)| *page).collect();
    revise_pages(&mut viewer.state.borrow_mut(), |page| {
        let priority = if visible.contains(&page) {
            Priority::Interactive
        } else if nearby.contains(&page) {
            Priority::Nearby
        } else {
            return None;
        };
        Some((priority, widths[spot_of(&sets, page).set]))
    });
    for spot in in_view {
        let page = layout.page(spot);
        let page = Rect {
            x: snapped(page.x, scale),
            y: snapped(page.y, scale),
            width: snapped(page.width, scale),
            height: snapped(page.height, scale),
        };
        let rect = (page.x, page.y, page.width, page.height);
        paint_page(viewer, cr, index_of(spot), widths[spot.set], rect, view, scale);
        if spot == focused {
            cr.set_source_rgba(0.20, 0.52, 0.89, 0.9);
            cr.set_line_width(2.0);
        } else {
            cr.set_source_rgba(0.0, 0.0, 0.0, 0.25);
            cr.set_line_width(1.0);
        }
        cr.rectangle(page.x, page.y, page.width, page.height);
        let _ = cr.stroke();
    }
    draw_headings(viewer, cr, &layout, area);
    for (page, width) in around {
        viewer.request_render(page, width, Priority::Nearby);
    }
    visible.extend(nearby);
    {
        let mut state = viewer.state.borrow_mut();
        state.detail.retain(|page, _| visible.contains(page));
        state.visible = visible;
    }
}

/// Draws the name of every page set in view above its pages. A report with one page set needs no headings.
fn draw_headings(viewer: &Viewer, cr: &cairo::Context, layout: &StackLayout, area: Rect) {
    let page_sets = viewer.config.page_sets.borrow();
    if page_sets.len() < 2 {
        return;
    }
    let active = viewer.state.borrow().focused.set;
    let shade = if relm4::adw::StyleManager::default().is_dark() { 1.0 } else { 0.0 };
    for (index, page_set) in page_sets.iter().enumerate() {
        let pages = layout.set(index);
        let top = pages.y - HEADING_PX;
        if top > area.y + area.height || pages.y < area.y {
            continue;
        }
        let text = viewer.paint.create_pango_layout(Some(&page_set.name));
        let mut font = viewer.paint.pango_context().font_description().unwrap_or_default();
        font.set_weight(gtk::pango::Weight::Bold);
        text.set_font_description(Some(&font));
        text.set_ellipsize(gtk::pango::EllipsizeMode::End);
        // It stays in view when the page set is scrolled sideways.
        let left = pages.x.max(area.x + PAGE_GAP_PX).min((pages.x + pages.width - MIN_HEADING_PX).max(pages.x));
        text.set_width((((pages.x + pages.width - left).max(MIN_HEADING_PX)) * f64::from(gtk::pango::SCALE)) as i32);
        cr.set_source_rgba(shade, shade, shade, if index == active { 0.85 } else { 0.55 });
        cr.move_to(left, top + (HEADING_PX - 10.0 - f64::from(text.pixel_size().1)) / 2.0);
        pangocairo::functions::show_layout(cr, &text);
    }
}

/// How the canvas is shown on the minimap: everything on it scaled by `scale`.
#[derive(Clone, Copy)]
struct MinimapGeometry {
    /// The part of the canvas with pages on it, which is what the minimap shows.
    pages: Rect,
    /// Minimap pixels per main-view pixel, the same on both axes.
    scale: f64,
}

impl MinimapGeometry {
    /// Fits the widest page set into the minimap pane, keeping the main view's proportions.
    fn new(layout: &StackLayout, panel_width: f64) -> Self {
        let pages = layout.pages();
        let page = layout.page(PageSpot::default()).width.max(1.0);
        let scale = ((panel_width - MINIMAP_PAD_PX * 2.0) / pages.width.max(1.0)).max(3.0 / page);
        Self { pages, scale }
    }

    /// A rectangle on the canvas as it is on the minimap.
    fn shrunk(&self, rect: Rect) -> Rect {
        Rect {
            x: MINIMAP_PAD_PX + (rect.x - self.pages.x) * self.scale,
            y: MINIMAP_PAD_PX + (rect.y - self.pages.y) * self.scale,
            width: rect.width * self.scale,
            height: rect.height * self.scale,
        }
    }

    /// The point on the canvas under a point on the minimap.
    fn canvas_point(&self, x: f64, y: f64) -> (f64, f64) {
        (self.pages.x + (x - MINIMAP_PAD_PX) / self.scale, self.pages.y + (y - MINIMAP_PAD_PX) / self.scale)
    }
}

/// The minimap's geometry now, with the layout of the canvas it shows.
fn minimap_geometry(viewer: &Viewer) -> Option<(StackLayout, MinimapGeometry)> {
    let layout = viewer.layout()?;
    let geometry = MinimapGeometry::new(&layout, viewer.state.borrow().minimap_width);
    Some((layout, geometry))
}

/// Paints a minimap thumbnail, `width` wide.
fn paint_thumbnail(cr: &cairo::Context, surface: &cairo::ImageSurface, (x, y, width): (f64, f64, f64), opacity: f64) {
    let _ = cr.save();
    cr.translate(x, y);
    let factor = width / f64::from(surface.width());
    cr.scale(factor, factor);
    let pattern = cairo::SurfacePattern::create(surface);
    pattern.set_filter(cairo::Filter::Good);
    let _ = cr.set_source(&pattern);
    let _ = if opacity < 1.0 { cr.paint_with_alpha(opacity) } else { cr.paint() };
    let _ = cr.restore();
}

/// Draws the visible part of the minimap with the main view's area outlined.
fn draw_minimap(viewer: &Rc<Viewer>, cr: &cairo::Context, width: i32, _height: i32) {
    if relm4::adw::StyleManager::default().is_dark() {
        cr.set_source_rgb(0.18, 0.18, 0.19);
    } else {
        cr.set_source_rgb(0.96, 0.96, 0.97);
    }
    let _ = cr.paint();
    let Some((layout, map)) = minimap_geometry(viewer) else { return };
    let (focused, single, sets) = {
        let mut state = viewer.state.borrow_mut();
        state.thumbnail_clock += 1;
        let Some(pages) = &state.pages else { return };
        (state.focused, state.single, pages.sets.clone())
    };
    let clock = viewer.state.borrow().thumbnail_clock;
    // Thumbnails are small and need not be sharp: the smallest standard width that covers the page.
    let thumb_widths: Vec<u32> = (0..sets.len())
        .map(|set| {
            let width = map.shrunk(layout.page(PageSpot { set, row: 0, col: 0 })).width;
            let widest = THUMBNAIL_WIDTHS_PX[THUMBNAIL_WIDTHS_PX.len() - 1];
            THUMBNAIL_WIDTHS_PX.iter().copied().find(|standard| f64::from(*standard) >= width).unwrap_or(widest)
        })
        .collect();
    let v = viewer.minimap_scroller.vadjustment();
    let shown = Rect {
        x: map.pages.x,
        y: map.canvas_point(0.0, v.value()).1,
        width: map.pages.width,
        height: v.page_size() / map.scale,
    };
    let shown = layout.pages_in(shown);
    {
        let wanted = shown.iter().map(|spot| (sets[spot.set].index(spot.row, spot.col), thumb_widths[spot.set])).collect();
        let mut state = viewer.state.borrow_mut();
        revise_thumbnails(&mut state, &wanted);
        state.thumbnail_widths.clone_from(&thumb_widths);
    }
    let now = Instant::now();
    let mut any_fading = false;
    for spot in shown {
        let Rect { x, y, width, height } = map.shrunk(layout.page(spot));
        let page_index = sets[spot.set].index(spot.row, spot.col);
        cr.set_source_rgb(1.0, 1.0, 1.0);
        cr.rectangle(x, y, width, height);
        let _ = cr.fill();
        // One that is not made for this size is shown until the one that is comes.
        let (surface, serves, fading) = {
            let mut state = viewer.state.borrow_mut();
            state.thumbnails.get_mut(&page_index).map_or((None, false, None), |thumbnail| {
                thumbnail.last_used = clock;
                (Some(thumbnail.surface.clone()), thumbnail.serves(thumb_widths[spot.set]), thumbnail.fading(now))
            })
        };
        if !serves {
            viewer.request_thumbnail(page_index, thumb_widths[spot.set]);
        }
        match (surface, fading) {
            (Some(surface), Some((old, shown))) => {
                any_fading = true;
                paint_thumbnail(cr, &old, (x, y, width), 1.0);
                paint_thumbnail(cr, &surface, (x, y, width), shown);
            }
            (Some(surface), None) => paint_thumbnail(cr, &surface, (x, y, width), 1.0),
            (None, _) => {}
        }
        cr.set_source_rgba(0.0, 0.0, 0.0, 0.3);
        cr.set_line_width(0.5);
        cr.rectangle(x, y, width, height);
        let _ = cr.stroke();
        if spot == focused {
            cr.set_source_rgba(0.20, 0.52, 0.89, 0.25);
            cr.rectangle(x, y, width, height);
            let _ = cr.fill();
        }
    }
    if any_fading {
        // Asking for a paint has no effect during one, so this asks at the start of the next frame.
        viewer.minimap.add_tick_callback(|minimap, _| {
            minimap.queue_draw();
            glib::ControlFlow::Break
        });
    }
    // A line across the panel in the middle of the space between two page sets.
    let shade = if relm4::adw::StyleManager::default().is_dark() { 1.0 } else { 0.0 };
    cr.set_source_rgba(shade, shade, shade, 0.35);
    cr.set_line_width(1.0);
    for set in 1..sets.len() {
        let y = (map.shrunk(layout.set(set)).y - SET_GAP_PX * map.scale / 2.0).floor() + 0.5;
        cr.move_to(MINIMAP_PAD_PX / 2.0, y);
        cr.line_to(f64::from(width) - MINIMAP_PAD_PX / 2.0, y);
        let _ = cr.stroke();
    }
    if single {
        return;
    }
    // The main view's visible area, scaled exactly like the pages so its shape matches.
    let Some(Rect { x, y, width, height }) = minimap_view_rect(viewer) else { return };
    cr.set_source_rgba(0.20, 0.52, 0.89, 0.18);
    cr.rectangle(x, y, width, height);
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
    let Some((layout, map)) = minimap_geometry(viewer) else { return };
    let (single, focused) = {
        let state = viewer.state.borrow();
        (state.single, state.focused)
    };
    let value = if single {
        let page = map.shrunk(layout.page(focused));
        page.y + page.height / 2.0 - mini.page_size() / 2.0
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
    if viewer.state.borrow().single {
        return None;
    }
    let (layout, map) = minimap_geometry(viewer)?;
    let panel_height = viewer.minimap_scroller.vadjustment().page_size();
    let view_height = viewer.scroller.vadjustment().page_size() * map.scale;
    let margins = (layout.height - map.pages.height) * map.scale;
    let top_at_start = MINIMAP_PAD_PX - map.pages.y * map.scale;
    let length = margins - view_height - 2.0 * MINIMAP_PAD_PX + panel_height;
    // A document that fits the panel has no track; the shaded view then cannot be dragged.
    (length > 1.0).then_some(MinimapTrack { top_at_start, length, scale: map.scale })
}

/// Returns the shaded rectangle on the minimap that shows what the main view displays.
fn minimap_view_rect(viewer: &Viewer) -> Option<Rect> {
    if viewer.state.borrow().single {
        return None;
    }
    let (_, map) = minimap_geometry(viewer)?;
    let h = viewer.scroller.hadjustment();
    let v = viewer.scroller.vadjustment();
    let (x, y) = viewer.scroll_position(&viewer.state.borrow());
    Some(map.shrunk(Rect { x, y, width: h.page_size(), height: v.page_size() }))
}

/// Moves the main view to the place under a minimap point.
fn jump_from_minimap(viewer: &Rc<Viewer>, x: f64, y: f64) {
    let Some((layout, map)) = minimap_geometry(viewer) else { return };
    let (x, y) = map.canvas_point(x, y);
    if viewer.state.borrow().single {
        viewer.focus(layout.nearest(x, y));
        viewer.show_single();
        return;
    }
    let (width, height) = viewer.viewport();
    let target = layout.clamped((x - width / 2.0, y - height / 2.0));
    viewer.scroll_to(&layout, target, true, false);
}

/// Moves to the page a number of rows and columns away. Rows go on from one page set into the next.
fn move_focus(viewer: &Rc<Viewer>, rows: isize, cols: isize) {
    let target = {
        let state = viewer.state.borrow();
        let Some(pages) = &state.pages else { return };
        moved(&pages.sets, state.focused, rows, cols)
    };
    go_to_page(viewer, target);
}

/// Moves to the previous or next page in reading order, through all page sets.
fn step_page(viewer: &Rc<Viewer>, delta: isize) {
    let target = {
        let state = viewer.state.borrow();
        let Some(pages) = &state.pages else { return };
        let PageSpot { set, row, col } = state.focused;
        let last = pages.plan.pages.len().saturating_sub(1);
        spot_of(&pages.sets, pages.sets[set].index(row, col).saturating_add_signed(delta).min(last))
    };
    go_to_page(viewer, target);
}

/// Makes a page the active one and scrolls to it.
fn go_to_page(viewer: &Rc<Viewer>, spot: PageSpot) {
    viewer.focus(spot);
    if viewer.state.borrow().single {
        viewer.show_single();
    } else {
        viewer.scroll_to_page(spot, true);
    }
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
            fit_tooltip: "Zoom to fit the whole page",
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
    // The canvas holds all the pages, so scrolling to it when it takes the keyboard would go back to the first one.
    if let Some(viewport) = scroller.child().and_downcast::<gtk::Viewport>() {
        viewport.set_scroll_to_focus(false);
    }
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
    let processors = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    let viewer = Rc::new(Viewer {
        state: RefCell::new(ViewerState {
            minimap_width: MINIMAP_WIDTH_PX,
            pages: None,
            zoom: 1.0,
            focused: PageSpot { set: initial_index, row: 0, col: 0 },
            cache: HashMap::new(),
            incomplete: HashSet::new(),
            seen_jobs: 0,
            in_flight_pages: HashSet::new(),
            detail: HashMap::new(),
            in_flight_details: HashMap::new(),
            collecting: false,
            pool: RenderPool::with_processors(raster_worker_factory(), processors.min(PAGE_WORKERS + 1)),
            animation: None,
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
            in_flight_thumbnails: HashSet::new(),
            thumbnail_widths: Vec::new(),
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
                // While the size keeps changing, the pages already drawn are resized to it.
                if (single || refit) && !viewer.state.borrow().cache.is_empty() {
                    viewer.begin_zoom();
                }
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
            viewer.minimap.queue_draw();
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
            if index < viewer.config.page_sets.borrow().len() && viewer.state.borrow().focused.set != index {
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
                Key::Home => go_to_page(&viewer, PageSpot::default()),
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
            let inside = rect.is_some_and(|Rect { x, y, width, height }| {
                strip_x >= x && strip_x <= x + width && strip_y >= y && strip_y <= y + height
            });
            if let (true, Some(rect)) = (inside, rect) {
                viewer.stop_animation();
                panning.set(Some((rect.y - strip_scroll, viewer.scroller.hadjustment().value())));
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
    viewer.open(initial_index, initial_place);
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
            let active = viewer.state.borrow().focused.set;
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
        // Page 1 is in the main view, page 2 is a small one beside it, pages 3 and 4 are off screen.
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
    fn a_thumbnail_fades_from_the_one_it_replaces_and_then_lets_go_of_it() {
        let start = Instant::now();
        let at = |seconds: f64| start + std::time::Duration::from_secs_f64(seconds);
        let mut page = Thumbnail { surface: surface(8, 8), from_page: true, last_used: 0, replaces: Some((surface(4, 4), start)) };
        let (old, shown) = page.fading(start).expect("the start of the change");
        assert_eq!((old.width(), shown), (4, 0.0));
        let (_, shown) = page.fading(at(THUMBNAIL_FADE_SECONDS / 2.0)).expect("the middle of the change");
        assert!((shown - 0.5).abs() < 0.01, "{shown}");
        assert!(page.fading(at(THUMBNAIL_FADE_SECONDS)).is_none());
        assert!(page.replaces.is_none(), "the old one takes no more memory");
    }

    #[test]
    fn thumbnails_used_longest_ago_go_first_and_current_ones_stay() {
        let mut thumbnails = HashMap::new();
        for page in 0..20usize {
            // Pages 0..10 were used by paint 1, pages 10..15 by paint 2, pages 15..20 by paint 3.
            let last_used = if page < 10 { 1 } else if page < 15 { 2 } else { 3 };
            thumbnails.insert(page, Thumbnail { surface: surface(4, 4), from_page: false, last_used, replaces: None });
        }
        trim_thumbnail_map(&mut thumbnails, 3, 10);
        assert!(thumbnails.len() <= 10);
        assert!((15..20).all(|page| thumbnails.contains_key(&page)), "the latest paint's thumbnails stay");
        assert!((0..10).all(|page| !thumbnails.contains_key(&page)), "the oldest are dropped first");
    }

    #[test]
    fn a_page_is_drawn_exactly_as_wide_as_it_is_shown() {
        assert_eq!(render_widths((612.0, 792.0), 1.0, 1.0), (612, 612));
        assert_eq!(render_widths((612.0, 792.0), 1.237, 2.0), (1514, 1514));
        // A page too big to draw whole is stood for by a smaller one.
        assert_eq!(render_widths((612.0, 792.0), 4.0, 2.0), (4896, STANDIN_WIDTH_PX));
        assert_eq!(snapped(10.3, 1.0), 10.0);
        assert_eq!(snapped(10.3, 2.0), 10.5);
    }

    #[test]
    fn the_furthest_of_equally_big_pages_goes_first() {
        let mut cache: HashMap<(usize, u32), cairo::ImageSurface> = (0..20).map(|page| ((page, 80), surface(10, 10))).collect();
        trim_surfaces(&mut cache, &mut HashSet::new(), &HashSet::from([10, 11]), 6 * 400);
        let mut left: Vec<usize> = cache.keys().map(|(page, _)| *page).collect();
        left.sort_unstable();
        assert_eq!(left.len(), 6);
        assert!(left.iter().all(|page| (8..=13).contains(page)), "{left:?}");
    }

    #[test]
    fn a_copy_of_the_drawn_page_serves_a_minimap_of_any_width() {
        let bars = Thumbnail { surface: surface(64, 80), from_page: false, last_used: 0, replaces: None };
        assert!(bars.serves(64) && !bars.serves(96));
        assert!(Thumbnail { from_page: true, ..bars }.serves(96));
    }
}
