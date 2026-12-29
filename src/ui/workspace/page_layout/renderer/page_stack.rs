//! Where the pages of every page set go in the page set viewer: the page sets follow each other down one long
//! canvas, and each is a grid of pages of one size.

use std::ops::Range;

use crate::ui::workspace::page_layout::renderer::pdf::page_size_points;
use crate::ui::workspace::page_layout::renderer::render_plan::{PageRenderPageRoleV1, PageRenderPageV1};

/// Least space around the pages.
pub(super) const STACK_MARGIN_PX: f64 = 72.0;
/// Space between neighboring pages of a page set.
pub(super) const PAGE_GAP_PX: f64 = 28.0;
/// Space between the pages of one page set and those of the next, which has the next one's heading in it.
pub(super) const SET_GAP_PX: f64 = 84.0;
/// How far above its first page the heading of a page set starts. Fits in the margin above the first page set too.
pub(super) const HEADING_PX: f64 = 38.0;

/// The pages of one page set.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct PageSetGrid {
    /// Place of its first page among the pages of all page sets.
    pub(super) first: usize,
    /// Number of pages.
    pub(super) count: usize,
    pub(super) rows: usize,
    pub(super) cols: usize,
    /// Width and height of a page, in points.
    pub(super) page: (f64, f64),
}

impl PageSetGrid {
    /// A page's place among the pages of all page sets.
    pub(super) fn index(&self, row: usize, col: usize) -> usize {
        self.first + (row * self.cols + col).min(self.count - 1)
    }
}

/// One page: its page set, and its row and column in it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct PageSpot {
    pub(super) set: usize,
    pub(super) row: usize,
    pub(super) col: usize,
}

/// A rectangle on the canvas, in pixels.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Rect {
    pub(super) x: f64,
    pub(super) y: f64,
    pub(super) width: f64,
    pub(super) height: f64,
}

/// Splits the pages of a plan into page sets. `columns` gives how many pages a page set has side by side, from its
/// first page. Every page set has at least one page.
pub(super) fn page_set_grids(pages: &[PageRenderPageV1], columns: impl Fn(&PageRenderPageV1) -> usize) -> Vec<PageSetGrid> {
    let starts: Vec<usize> =
        (0..pages.len()).filter(|index| *index == 0 || pages[*index].role == PageRenderPageRoleV1::Primary).collect();
    let ends = starts.iter().skip(1).copied().chain([pages.len()]);
    starts
        .iter()
        .zip(ends)
        .map(|(&first, end)| {
            let count = end - first;
            let cols = columns(&pages[first]).clamp(1, count);
            PageSetGrid { first, count, rows: count.div_ceil(cols), cols, page: page_size_points(&pages[first].page_setup) }
        })
        .collect()
}

/// The page `index` places from the start of the first page set.
pub(super) fn spot_of(grids: &[PageSetGrid], index: usize) -> PageSpot {
    let set = grids.iter().rposition(|grid| grid.first <= index).unwrap_or(0);
    let Some(grid) = grids.get(set) else { return PageSpot::default() };
    let within = (index - grid.first).min(grid.count - 1);
    PageSpot { set, row: within / grid.cols, col: within % grid.cols }
}

/// The page reached by moving a number of rows and columns. Moving past the first or last row goes on into the page set
/// before or after.
pub(super) fn moved(grids: &[PageSetGrid], from: PageSpot, rows: isize, cols: isize) -> PageSpot {
    let row = from.row as isize + rows;
    let (set, row) = if row < 0 && from.set > 0 {
        (from.set - 1, grids[from.set - 1].rows as isize - 1)
    } else if row >= grids[from.set].rows as isize && from.set + 1 < grids.len() {
        (from.set + 1, 0)
    } else {
        (from.set, row)
    };
    let grid = &grids[set];
    let row = row.clamp(0, grid.rows as isize - 1) as usize;
    let col = (from.col as isize + cols).clamp(0, grid.cols as isize - 1) as usize;
    spot_of(grids, grid.index(row, col))
}

/// The pages of one page set on the canvas.
#[derive(Clone, Copy, Debug)]
struct Placed {
    grid: PageSetGrid,
    x: f64,
    y: f64,
    /// Size of one page.
    page: (f64, f64),
}

impl Placed {
    fn bottom(&self) -> f64 {
        self.y + span(self.grid.rows, self.page.1)
    }
}

/// Length of a run of pages with the gaps between them.
fn span(count: usize, page: f64) -> f64 {
    count as f64 * page + count.saturating_sub(1) as f64 * PAGE_GAP_PX
}

/// The canvas at one zoom level and size of the viewport.
///
/// The first pages of all rows have their middles in one line, so scrolling down passes from one page set to the next
/// without having to scroll sideways, whatever sizes their pages have.
pub(super) struct StackLayout {
    sets: Vec<Placed>,
    pub(super) width: f64,
    pub(super) height: f64,
    viewport: (f64, f64),
}

impl StackLayout {
    pub(super) fn new(grids: &[PageSetGrid], zoom: f64, viewport: (f64, f64)) -> Self {
        let size = |grid: &PageSetGrid| (grid.page.0 * zoom, grid.page.1 * zoom);
        // Any page can be brought to the middle of the viewport.
        let margin = |viewport: f64, page: f64| ((viewport - page) / 2.0).max(STACK_MARGIN_PX);
        let middle = grids.iter().map(|grid| margin(viewport.0, size(grid).0) + size(grid).0 / 2.0).fold(0.0, f64::max);
        let mut y = grids.first().map_or(0.0, |grid| margin(viewport.1, size(grid).1));
        let mut sets = Vec::with_capacity(grids.len());
        for grid in grids {
            let placed = Placed { grid: *grid, x: middle - size(grid).0 / 2.0, y, page: size(grid) };
            y = placed.bottom() + SET_GAP_PX;
            sets.push(placed);
        }
        let right = |set: &Placed| set.x + span(set.grid.cols, set.page.0) + margin(viewport.0, set.page.0);
        Self {
            width: sets.iter().map(right).fold(0.0, f64::max),
            height: sets.last().map_or(0.0, |set| set.bottom() + margin(viewport.1, set.page.1)),
            sets,
            viewport,
        }
    }

    /// The rectangle around all pages.
    pub(super) fn pages(&self) -> Rect {
        let left = self.sets.iter().map(|set| set.x).fold(f64::INFINITY, f64::min);
        let right = self.sets.iter().map(|set| set.x + span(set.grid.cols, set.page.0)).fold(0.0, f64::max);
        let (top, bottom) = (self.sets.first().map_or(0.0, |set| set.y), self.sets.last().map_or(0.0, Placed::bottom));
        Rect { x: left.min(right), y: top, width: (right - left).max(0.0), height: bottom - top }
    }

    /// The rectangle around the pages of one page set.
    pub(super) fn set(&self, set: usize) -> Rect {
        let placed = &self.sets[set];
        Rect { x: placed.x, y: placed.y, width: span(placed.grid.cols, placed.page.0), height: placed.bottom() - placed.y }
    }

    pub(super) fn page(&self, spot: PageSpot) -> Rect {
        let set = &self.sets[spot.set];
        Rect {
            x: set.x + spot.col as f64 * (set.page.0 + PAGE_GAP_PX),
            y: set.y + spot.row as f64 * (set.page.1 + PAGE_GAP_PX),
            width: set.page.0,
            height: set.page.1,
        }
    }

    /// The page nearest a point.
    pub(super) fn nearest(&self, x: f64, y: f64) -> PageSpot {
        let set = (1..self.sets.len()).rev().find(|set| y >= (self.sets[set - 1].bottom() + self.sets[*set].y) / 2.0).unwrap_or(0);
        let Some(placed) = self.sets.get(set) else { return PageSpot::default() };
        let along = |value: f64, start: f64, page: f64, count: usize| {
            (((value - start + PAGE_GAP_PX / 2.0) / (page + PAGE_GAP_PX)).floor().max(0.0) as usize).min(count - 1)
        };
        let row = along(y, placed.y, placed.page.1, placed.grid.rows);
        let col = along(x, placed.x, placed.page.0, placed.grid.cols);
        // The last row may have fewer pages than the others.
        let within = placed.grid.index(row, col) - placed.grid.first;
        PageSpot { set, row: within / placed.grid.cols, col: within % placed.grid.cols }
    }

    /// The pages that are at least partly in `area`, in reading order.
    pub(super) fn pages_in(&self, area: Rect) -> Vec<PageSpot> {
        let mut spots = Vec::new();
        for (set, placed) in self.sets.iter().enumerate() {
            for row in touched(placed.y, placed.page.1, placed.grid.rows, area.y, area.y + area.height) {
                for col in touched(placed.x, placed.page.0, placed.grid.cols, area.x, area.x + area.width) {
                    if row * placed.grid.cols + col < placed.grid.count {
                        spots.push(PageSpot { set, row, col });
                    }
                }
            }
        }
        spots
    }

    /// The nearest possible scroll position to one.
    pub(super) fn clamped(&self, (x, y): (f64, f64)) -> (f64, f64) {
        (
            x.clamp(0.0, (self.width.ceil() - self.viewport.0).max(0.0)),
            y.clamp(0.0, (self.height.ceil() - self.viewport.1).max(0.0)),
        )
    }

    /// The point of a page that is in the middle of the viewport at a scroll position, as shares of its width and height.
    pub(super) fn point_at(&self, spot: PageSpot, scroll: (f64, f64)) -> (f64, f64) {
        let page = self.page(spot);
        (
            (scroll.0 + self.viewport.0 / 2.0 - page.x) / page.width,
            (scroll.1 + self.viewport.1 / 2.0 - page.y) / page.height,
        )
    }

    /// The nearest possible scroll position that has a point of a page in the middle of the viewport.
    pub(super) fn scroll_to(&self, spot: PageSpot, point: (f64, f64)) -> (f64, f64) {
        let page = self.page(spot);
        self.clamped((
            page.x + point.0 * page.width - self.viewport.0 / 2.0,
            page.y + point.1 * page.height - self.viewport.1 / 2.0,
        ))
    }

    /// The scroll position that shows the start of a page set: its first page in the middle, or its top left corner and
    /// the heading when the page is bigger than the viewport.
    pub(super) fn start_of(&self, set: usize) -> (f64, f64) {
        let spot = PageSpot { set, row: 0, col: 0 };
        let page = self.page(spot);
        let middle = self.scroll_to(spot, (0.5, 0.5));
        let corner = self.clamped((page.x - PAGE_GAP_PX, page.y - HEADING_PX - PAGE_GAP_PX / 2.0));
        (
            if page.width > self.viewport.0 { corner.0 } else { middle.0 },
            if page.height > self.viewport.1 { corner.1 } else { middle.1 },
        )
    }

    /// The scroll position after a change from `before` to this layout that keeps what was at `anchor` in the viewport
    /// where it was.
    pub(super) fn keep(&self, before: &StackLayout, scroll: (f64, f64), anchor: (f64, f64)) -> (f64, f64) {
        let (x, y) = (scroll.0 + anchor.0, scroll.1 + anchor.1);
        let spot = before.nearest(x, y);
        let (old, new) = (before.page(spot), self.page(spot));
        // Beside a page, the distance to it stays the same, as the gaps do not grow with the zoom.
        let along = |value: f64, old: f64, old_size: f64, new: f64, new_size: f64| {
            let share = ((value - old) / old_size).clamp(0.0, 1.0);
            new + share * new_size + (value - old - share * old_size)
        };
        self.clamped((
            along(x, old.x, old.width, new.x, new.width) - anchor.0,
            along(y, old.y, old.height, new.y, new.height) - anchor.1,
        ))
    }
}

/// Which of a run of pages are at least partly between two positions.
fn touched(start: f64, page: f64, count: usize, from: f64, to: f64) -> Range<usize> {
    let pitch = page + PAGE_GAP_PX;
    let first = (((from - start - page) / pitch).ceil().max(0.0) as usize).min(count);
    let end = (((to - start) / pitch).floor() + 1.0).max(0.0) as usize;
    first..end.clamp(first, count)
}

#[cfg(test)]
mod tests {
    use super::*;

    const VIEWPORT: (f64, f64) = (800.0, 600.0);

    /// Page sets given as (pages, columns, page size).
    fn grids(sets: &[(usize, usize, (f64, f64))]) -> Vec<PageSetGrid> {
        let mut first = 0;
        sets.iter()
            .map(|&(count, cols, page)| {
                let grid = PageSetGrid { first, count, rows: count.div_ceil(cols), cols, page };
                first += count;
                grid
            })
            .collect()
    }

    fn at(set: usize, row: usize, col: usize) -> PageSpot {
        PageSpot { set, row, col }
    }

    fn mixed() -> Vec<PageSetGrid> {
        grids(&[(3, 1, (612.0, 792.0)), (6, 3, (792.0, 612.0)), (1, 1, (200.0, 100.0))])
    }

    #[test]
    fn pages_are_counted_through_all_page_sets() {
        let grids = mixed();
        for index in 0..10 {
            let spot = spot_of(&grids, index);
            assert_eq!(grids[spot.set].index(spot.row, spot.col), index);
        }
        assert_eq!(spot_of(&grids, 7), at(1, 1, 1));
        assert_eq!(spot_of(&grids, 99), at(2, 0, 0));
    }

    #[test]
    fn moving_goes_on_into_the_next_page_set_and_stops_at_the_ends() {
        let grids = mixed();
        assert_eq!(moved(&grids, at(0, 2, 0), 1, 0), at(1, 0, 0));
        assert_eq!(moved(&grids, at(1, 0, 2), -1, 0), at(0, 2, 0), "there is no third column there");
        assert_eq!(moved(&grids, at(1, 0, 2), 0, 1), at(1, 0, 2));
        assert_eq!(moved(&grids, at(0, 0, 0), -1, 0), at(0, 0, 0));
        assert_eq!(moved(&grids, at(2, 0, 0), 1, 0), at(2, 0, 0));
    }

    #[test]
    fn first_pages_line_up_and_page_sets_do_not_overlap() {
        for zoom in [0.1, 0.7, 3.0] {
            let layout = StackLayout::new(&mixed(), zoom, VIEWPORT);
            let middle = |set| layout.page(at(set, 0, 0)).x + layout.page(at(set, 0, 0)).width / 2.0;
            assert!((middle(0) - middle(1)).abs() < 1e-6 && (middle(1) - middle(2)).abs() < 1e-6);
            for set in 1..3 {
                let above = layout.set(set - 1);
                assert!((layout.set(set).y - above.y - above.height - SET_GAP_PX).abs() < 1e-6);
            }
        }
    }

    #[test]
    fn every_page_can_be_brought_to_the_middle_and_is_then_the_nearest() {
        let grids = mixed();
        for zoom in [0.1, 0.7, 3.0] {
            let layout = StackLayout::new(&grids, zoom, VIEWPORT);
            for index in 0..10 {
                let spot = spot_of(&grids, index);
                let scroll = layout.scroll_to(spot, (0.5, 0.5));
                let point = layout.point_at(spot, scroll);
                assert!((point.0 - 0.5).abs() < 1e-6 && (point.1 - 0.5).abs() < 1e-6, "{spot:?} at {zoom}: {point:?}");
                assert_eq!(layout.nearest(scroll.0 + 400.0, scroll.1 + 300.0), spot);
            }
        }
    }

    #[test]
    fn the_pages_in_an_area_are_those_it_touches() {
        let grids = mixed();
        for zoom in [0.1, 0.7, 3.0] {
            let layout = StackLayout::new(&grids, zoom, VIEWPORT);
            for step in 0..60 {
                let y = layout.height * f64::from(step) / 60.0;
                let area = Rect { x: 90.0, y, width: 500.0, height: 300.0 };
                let touches = |page: Rect| {
                    page.x <= area.x + area.width && page.x + page.width >= area.x && page.y <= y + area.height && page.y + page.height >= y
                };
                let expected: Vec<PageSpot> =
                    (0..10).map(|index| spot_of(&grids, index)).filter(|spot| touches(layout.page(*spot))).collect();
                assert_eq!(layout.pages_in(area), expected);
            }
        }
    }

    #[test]
    fn a_place_follows_its_page_when_other_page_sets_change() {
        let point = (0.6, 0.25);
        let before = StackLayout::new(&mixed(), 1.0, VIEWPORT);
        let kept = before.point_at(at(1, 1, 0), before.scroll_to(at(1, 1, 0), point));
        // The page set above has many more pages now.
        let longer = grids(&[(30, 1, (612.0, 792.0)), (6, 3, (792.0, 612.0)), (1, 1, (200.0, 100.0))]);
        let after = StackLayout::new(&longer, 1.0, VIEWPORT);
        let now = after.point_at(at(1, 1, 0), after.scroll_to(at(1, 1, 0), kept));
        assert!((now.0 - point.0).abs() < 1e-6 && (now.1 - point.1).abs() < 1e-6);
    }

    #[test]
    fn a_place_that_no_longer_exists_becomes_the_nearest_that_does() {
        let layout = StackLayout::new(&grids(&[(2, 1, (700.0, 1000.0))]), 1.0, VIEWPORT);
        assert_eq!(layout.scroll_to(at(0, 1, 0), (0.5, 3.0)).1, layout.height.ceil() - VIEWPORT.1);
        assert_eq!(layout.scroll_to(at(0, 0, 0), (0.5, -2.0)).1, 0.0);
    }

    #[test]
    fn zooming_keeps_the_point_under_the_pointer_however_far_down_it_is() {
        let grids = grids(&[(200, 1, (612.0, 792.0)), (90, 3, (792.0, 612.0))]);
        let before = StackLayout::new(&grids, 1.0, VIEWPORT);
        let after = StackLayout::new(&grids, 1.7, VIEWPORT);
        let spot = at(1, 25, 1);
        let scroll = before.scroll_to(spot, (0.3, 0.6));
        let anchor = (400.0, 300.0);
        let now = after.point_at(spot, after.keep(&before, scroll, anchor));
        assert!((now.0 - 0.3).abs() < 1e-6 && (now.1 - 0.6).abs() < 1e-6, "{now:?}");
    }

    #[test]
    fn a_big_page_set_starts_at_its_corner_and_a_small_one_in_the_middle() {
        let small = StackLayout::new(&mixed(), 0.5, VIEWPORT);
        assert_eq!(small.start_of(1), small.scroll_to(at(1, 0, 0), (0.5, 0.5)));
        let big = StackLayout::new(&mixed(), 3.0, VIEWPORT);
        let page = big.page(at(1, 0, 0));
        let (x, y) = big.start_of(1);
        assert!(x < page.x && y < page.y - HEADING_PX && y > page.y - SET_GAP_PX);
    }
}
