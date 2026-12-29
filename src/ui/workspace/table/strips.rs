//! The drawn pieces of the table, kept so that scrolling only draws what comes into view.
//!
//! The body is cut into strips: a few rows by a few columns, or a few rows of the gutter. A strip is drawn once to a
//! picture, and the picture is put on the screen for as long as nothing in it changes. Text is what takes the time, so
//! there is a limit to how much of it is drawn in one paint while the table scrolls. What is over the limit is shown
//! with bars in place of its text, and drawn in the paints that follow. A strip that was scrolled past is never drawn.
//!
//! When the table rests, the strips above and below the view are drawn ahead, one at a time.

use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::time::{Duration, Instant};

use relm4::gtk::cairo;

use super::grid::{BodyText, GridLayout, GridPainter};
use crate::state::ReportSelection;

/// How long a paint may spend on text while the table scrolls. One strip is always drawn.
const TEXT_TIME_PER_PAINT: Duration = Duration::from_millis(6);
/// About how large a strip is, in pixels of the screen.
const STRIP_SIZE_PX: (f64, f64) = (512.0, 256.0);
/// The most columns and rows in a strip, which limits the time a strip takes in a table zoomed far out.
const STRIP_CELLS: (usize, usize) = (32, 64);
/// The strips kept take at most this much memory, or this many times what the view takes when that is more.
const KEPT_BYTES: usize = 64 * 1024 * 1024;
const KEPT_VIEWS: usize = 5;

/// Everything that all strips depend on. When it changes, none of them can be used any more.
#[derive(Clone, PartialEq)]
struct Look {
    zoom: f64,
    scale: f64,
    column_widths: Vec<f64>,
    row_heights: (f64, f64),
    gutter: f64,
    colors: [(f64, f64, f64, f64); 2],
    row_numbers: bool,
    alternate_rows: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct StripKey {
    /// Which strip from the top.
    row: usize,
    /// Which strip from the left; the gutter when there is none.
    column: Option<usize>,
    /// Stands for what is selected in it.
    selection: u64,
}

struct Strip {
    surface: cairo::ImageSurface,
    last_used: u64,
}

/// What a paint did, and so what is left to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Painted {
    /// All text is there.
    Complete,
    /// Some strips have bars for now, and another paint should follow.
    WithBars,
}

/// The strips of one table.
#[derive(Default)]
pub(super) struct Strips {
    look: Option<Look>,
    /// Rows in a strip, and the first and last column of each strip from the left.
    rows: usize,
    columns: Vec<(usize, usize)>,
    kept: HashMap<StripKey, Strip>,
    /// Counts paints; a strip remembers the paint that last used it.
    clock: u64,
    /// The scroll position of the last paint, and whether it left bars.
    position: (f64, f64),
    unfinished: bool,
}

/// The place on whole pixels of the screen nearest to `value`, with `scale` pixels to a unit.
pub(super) fn snapped(value: f64, scale: f64) -> f64 {
    (value * scale).round() / scale
}

impl Strips {
    /// Draws the body and the gutter inside `view`, given as left, top, right and bottom in content coordinates. The
    /// origin of the context is the origin of the content, and is on a whole pixel of the screen.
    pub(super) fn paint(&mut self, painter: &GridPainter, cr: &cairo::Context, view: (f64, f64, f64, f64), scale: f64) -> Painted {
        self.paint_within(painter, cr, view, scale, TEXT_TIME_PER_PAINT)
    }

    fn paint_within(&mut self, painter: &GridPainter, cr: &cairo::Context, view: (f64, f64, f64, f64), scale: f64, limit: Duration) -> Painted {
        let changed = self.follow(painter, scale);
        let scrolled = self.position != (view.0, view.1);
        // Zooming, resizing and selecting show their result at once. Only scrolling is limited.
        let limited = !changed && (scrolled || self.unfinished);
        self.position = (view.0, view.1);
        self.clock += 1;
        // Only the time spent on text counts, and not what it takes to put ready strips on the screen.
        let mut spent = Duration::ZERO;
        let mut drawn = 0;
        self.unfinished = false;
        for (row, column) in self.in_area(painter.layout, view) {
            let (key, selection) = self.key(painter.selection, row, column);
            if !self.kept.contains_key(&key) {
                // Row numbers are always there, so that it can be seen where a fast scroll has got to.
                if limited && column.is_some() && drawn > 0 && spent >= limit {
                    self.unfinished = true;
                    self.draw_with_bars(painter, &selection, cr, (row, column), scale);
                    continue;
                }
                drawn += usize::from(column.is_some());
                let started = Instant::now();
                let Some(surface) = self.drawn(painter, &selection, (row, column), scale) else { continue };
                spent += started.elapsed();
                self.kept.insert(key, Strip { surface, last_used: self.clock });
            }
            let Some(strip) = self.kept.get_mut(&key) else { continue };
            strip.last_used = self.clock;
            let (x, y, _, _) = self.place(painter.layout, (row, column), scale);
            let _ = cr.save();
            cr.translate(x / scale, y / scale);
            cr.scale(1.0 / scale, 1.0 / scale);
            let pattern = cairo::SurfacePattern::create(&self.kept[&key].surface);
            pattern.set_filter(cairo::Filter::Nearest);
            let _ = cr.set_source(&pattern);
            let _ = cr.paint();
            let _ = cr.restore();
        }
        self.trim(view, scale);
        if self.unfinished { Painted::WithBars } else { Painted::Complete }
    }

    /// Draws one strip that is not in view yet but would be after a little scrolling. Returns whether there was one.
    pub(super) fn draw_ahead(&mut self, painter: &GridPainter, view: (f64, f64, f64, f64), scale: f64) -> bool {
        if self.look.is_none() || self.follow(painter, scale) {
            return false;
        }
        let height = view.3 - view.1;
        for area in [(view.0, view.3, view.2, view.3 + height), (view.0, view.1 - height, view.2, view.1)] {
            for (row, column) in self.in_area(painter.layout, area) {
                let (key, selection) = self.key(painter.selection, row, column);
                if self.kept.contains_key(&key) {
                    continue;
                }
                let Some(surface) = self.drawn(painter, &selection, (row, column), scale) else { continue };
                // As if it was in the last paint, so that it is not the first to go.
                self.kept.insert(key, Strip { surface, last_used: self.clock });
                return true;
            }
        }
        false
    }

    /// Takes over the look of the table. Returns whether it has changed, which leaves no strip that can be used.
    fn follow(&mut self, painter: &GridPainter, scale: f64) -> bool {
        let layout = painter.layout;
        let look = Look {
            zoom: layout.zoom(),
            scale,
            column_widths: layout.base_column_widths().to_vec(),
            row_heights: layout.base_row_heights(),
            gutter: layout.selector_width(),
            colors: [painter.style.foreground, painter.style.background],
            row_numbers: painter.show_row_numbers,
            alternate_rows: painter.alternate_rows,
        };
        if self.look.as_ref() == Some(&look) {
            return false;
        }
        self.look = Some(look);
        self.kept.clear();
        let (width, height) = (STRIP_SIZE_PX.0 / scale, STRIP_SIZE_PX.1 / scale);
        self.rows = ((height / layout.row_height(0)).round() as usize).clamp(1, STRIP_CELLS.1);
        self.columns.clear();
        let mut first = 0;
        for column in 0..layout.column_count() {
            let full = layout.column_right(column) - layout.column_left(first) >= width || column - first + 1 >= STRIP_CELLS.0;
            if full || column + 1 == layout.column_count() {
                self.columns.push((first, column));
                first = column + 1;
            }
        }
        true
    }

    /// The strips in an area of the content, the gutter's first.
    fn in_area(&self, layout: &GridLayout, (left, top, right, bottom): (f64, f64, f64, f64)) -> Vec<(usize, Option<usize>)> {
        if bottom <= layout.header_height() || top >= layout.content_height() {
            return Vec::new();
        }
        let Some((first_row, last_row)) = layout.visible_rows(top, bottom) else { return Vec::new() };
        let rows = first_row / self.rows..=last_row / self.rows;
        let mut strips = Vec::new();
        if left < layout.selector_width() {
            strips.extend(rows.clone().map(|row| (row, None)));
        }
        if let Some((first, last)) = layout.visible_columns(left, right).filter(|_| left < layout.content_width()) {
            let columns = self.columns.partition_point(|(_, end)| *end < first)..self.columns.partition_point(|(start, _)| *start <= last);
            strips.extend(rows.flat_map(|row| columns.clone().map(move |column| (row, Some(column)))));
        }
        strips
    }

    /// The first and last row of a strip, and its first and last column.
    fn cells(&self, layout: &GridLayout, (row, column): (usize, Option<usize>)) -> ((usize, usize), Option<(usize, usize)>) {
        let first = row * self.rows;
        ((first, (first + self.rows).min(layout.row_count()) - 1), column.map(|column| self.columns[column]))
    }

    /// Where a strip is, in whole pixels of the screen: left, top, width and height.
    fn place(&self, layout: &GridLayout, strip: (usize, Option<usize>), scale: f64) -> (f64, f64, f64, f64) {
        let ((first_row, last_row), columns) = self.cells(layout, strip);
        let (left, right) = columns.map_or((0.0, layout.selector_width()), |(first, last)| (layout.column_left(first), layout.column_right(last)));
        let pixel = |value: f64| (value * scale).round();
        let (x, y) = (pixel(left), pixel(layout.row_top(first_row)));
        (x, y, pixel(right) - x, pixel(layout.row_bottom(last_row)) - y)
    }

    /// The key of a strip, and the part of the selection that shows in it.
    fn key(&self, selection: &[ReportSelection], row: usize, column: Option<usize>) -> (StripKey, Vec<ReportSelection>) {
        let rows = row * self.rows..(row + 1) * self.rows;
        let columns = column.map(|column| self.columns[column].0..self.columns[column].1 + 1);
        let in_columns = |column: usize| columns.as_ref().is_some_and(|columns| columns.contains(&column));
        let mut hash = 0u64;
        let mut inside = Vec::new();
        for item in selection {
            let part = match item {
                ReportSelection::All | ReportSelection::AllWithHeaders => (0, 0, 0),
                ReportSelection::Row { row } if rows.contains(row) => (1, *row, 0),
                ReportSelection::Column { column } if in_columns(*column) => (2, 0, *column),
                ReportSelection::DataCell { row, column } if rows.contains(row) && in_columns(*column) => (3, *row, *column),
                _ => continue,
            };
            let mut hasher = DefaultHasher::new();
            part.hash(&mut hasher);
            // The order in which things were selected makes no difference to what is seen.
            hash = hash.wrapping_add(hasher.finish());
            inside.push(item.clone());
        }
        (StripKey { row, column, selection: hash }, inside)
    }

    /// Draws a strip to a picture of its own.
    fn drawn(&self, painter: &GridPainter, selection: &[ReportSelection], strip: (usize, Option<usize>), scale: f64) -> Option<cairo::ImageSurface> {
        let (x, y, width, height) = self.place(painter.layout, strip, scale);
        let surface = cairo::ImageSurface::create(cairo::Format::Rgb24, width.max(1.0) as i32, height.max(1.0) as i32).ok()?;
        let cr = cairo::Context::new(&surface).ok()?;
        let background = painter.style.background;
        cr.set_source_rgb(background.0, background.1, background.2);
        cr.paint().ok()?;
        cr.scale(scale, scale);
        cr.translate(-x / scale, -y / scale);
        super::grid::use_table_text(&cr);
        let (rows, columns) = self.cells(painter.layout, strip);
        GridPainter { selection, ..*painter }.draw_body(&cr, rows, columns, BodyText::Drawn);
        drop(cr);
        Some(surface)
    }

    /// Draws a strip on the screen with bars in place of its text.
    fn draw_with_bars(&self, painter: &GridPainter, selection: &[ReportSelection], cr: &cairo::Context, strip: (usize, Option<usize>), scale: f64) {
        let (x, y, width, height) = self.place(painter.layout, strip, scale);
        let (rows, columns) = self.cells(painter.layout, strip);
        let _ = cr.save();
        cr.rectangle(x / scale, y / scale, width / scale, height / scale);
        cr.clip();
        GridPainter { selection, ..*painter }.draw_body(cr, rows, columns, BodyText::Bars);
        let _ = cr.restore();
    }

    /// Lets go of the strips that were used longest ago once they take too much memory.
    fn trim(&mut self, view: (f64, f64, f64, f64), scale: f64) {
        let bytes = |strip: &Strip| strip.surface.stride().max(0) as usize * strip.surface.height().max(0) as usize;
        let shown = ((view.2 - view.0) * (view.3 - view.1) * scale * scale * 4.0).max(0.0) as usize;
        let limit = KEPT_BYTES.max(shown * KEPT_VIEWS);
        let mut total: usize = self.kept.values().map(bytes).sum();
        if total <= limit {
            return;
        }
        let mut old: Vec<(StripKey, u64, usize)> =
            self.kept.iter().filter(|(_, strip)| strip.last_used != self.clock).map(|(key, strip)| (*key, strip.last_used, bytes(strip))).collect();
        old.sort_by_key(|(_, used, _)| *used);
        for (key, _, size) in old {
            if total <= limit {
                break;
            }
            self.kept.remove(&key);
            total -= size;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app_settings::NullDisplayMode;
    use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};
    use crate::ui::workspace::table::CellFormats;
    use crate::ui::workspace::table::grid::GridStyle;
    use crate::ui::workspace::table::grid::tests::fitting_fixture;

    const VIEW: (f64, f64) = (900.0, 600.0);
    const NO_LIMIT: Duration = Duration::from_secs(60);

    struct Table {
        result: QueryResult,
        formats: CellFormats,
        style: GridStyle,
        layout: GridLayout,
        selection: Vec<ReportSelection>,
        strips: Strips,
    }

    impl Table {
        fn new(zoom: f64) -> Self {
            let (_, mut style) = fitting_fixture();
            style.selected_background = (0.7, 0.9, 0.9, 1.0);
            let result = QueryResult {
                columns: (0..20).map(|column| ResultColumn::new(format!("Column {column}"), None)).collect(),
                rows: (0..500)
                    .map(|row| ResultRow {
                        values: (0..20)
                            .map(|column| ResultCell::value(if column == 3 { "a longer text ".repeat(row % 9 + 1) } else { format!("Value {row} {column}") }))
                            .collect(),
                    })
                    .collect(),
                row_count: 500,
            };
            let formats = CellFormats::for_null_display(&result, NullDisplayMode::Blank);
            let layout = GridLayout::new(vec![101.0; 20], 500, zoom);
            Self { result, formats, style, layout, selection: Vec::new(), strips: Strips::default() }
        }

        /// Paints with the view at a scroll position. Returns what was done, how many strips it drew, and the picture.
        fn paint(&mut self, (left, top): (f64, f64), limit: Duration) -> (Painted, usize, Vec<u8>) {
            let Self { result, formats, style, layout, selection, strips } = self;
            let painter = GridPainter { layout, result, formats, selection, style, freeze_header: true, show_row_numbers: true, alternate_rows: true };
            let before: Vec<StripKey> = strips.kept.keys().copied().collect();
            let mut surface = cairo::ImageSurface::create(cairo::Format::Rgb24, VIEW.0 as i32, VIEW.1 as i32).expect("a surface");
            let painted = {
                let cr = cairo::Context::new(&surface).expect("a context");
                cr.set_source_rgb(1.0, 1.0, 1.0);
                cr.paint().expect("paper");
                cr.translate(-left, -top);
                strips.paint_within(&painter, &cr, (left, top, left + VIEW.0, top + VIEW.1), 1.0, limit)
            };
            let new = strips.kept.keys().filter(|key| !before.contains(key)).count();
            surface.flush();
            let pixels = surface.data().expect("pixels").to_vec();
            (painted, new, pixels)
        }
    }

    #[test]
    fn a_fast_scroll_shows_bars_first_and_the_text_after() {
        let mut table = Table::new(1.0);
        assert_eq!(table.paint((0.0, 0.0), Duration::ZERO).0, Painted::Complete, "what is shown first is shown whole");
        let (painted, _, bars) = table.paint((0.0, 9000.0), Duration::ZERO);
        assert_eq!(painted, Painted::WithBars);
        // Each paint that follows adds something, until it is all there.
        let mut paints = 0;
        let text = loop {
            let (painted, new, pixels) = table.paint((0.0, 9000.0), Duration::ZERO);
            assert_eq!(new, 1);
            paints += 1;
            if painted == Painted::Complete {
                break pixels;
            }
            assert!(paints < 100, "the text never comes");
        };
        assert!(bars != text);
        assert!(text == Table::new(1.0).paint((0.0, 9000.0), NO_LIMIT).2, "in the end it is the same as without a limit");
    }

    #[test]
    fn scrolling_a_little_draws_only_what_comes_into_view() {
        let mut table = Table::new(1.0);
        let all = table.paint((0.0, 1000.0), NO_LIMIT).1;
        assert_eq!(table.paint((0.0, 1001.0), NO_LIMIT).1, 0);
        let more = table.paint((0.0, 1300.0), NO_LIMIT).1;
        assert!(more > 0 && more < all, "{more} of {all}");
        // Back again, everything is still there.
        assert_eq!(table.paint((0.0, 1000.0), NO_LIMIT).1, 0);
    }

    #[test]
    fn selecting_draws_only_the_strip_it_is_in_and_shows_at_once() {
        let mut table = Table::new(1.0);
        let plain = table.paint((0.0, 0.0), NO_LIMIT).2;
        table.selection = vec![ReportSelection::DataCell { row: 2, column: 1 }, ReportSelection::DataCell { row: 3, column: 1 }];
        let (painted, new, selected) = table.paint((0.0, 0.0), Duration::ZERO);
        assert_eq!((painted, new), (Painted::Complete, 1));
        assert!(plain != selected);
        table.selection.reverse();
        assert_eq!(table.paint((0.0, 0.0), NO_LIMIT).1, 0, "the order of the selection does not show");
        table.selection.clear();
        assert!(table.paint((0.0, 0.0), NO_LIMIT).2 == plain);
        // A selected row shows in its number too.
        table.selection = vec![ReportSelection::Row { row: 2 }];
        assert!(table.paint((0.0, 0.0), NO_LIMIT).1 >= 3);
    }

    #[test]
    fn zooming_draws_everything_again_at_once() {
        let mut table = Table::new(1.0);
        table.paint((0.0, 0.0), NO_LIMIT);
        table.layout.set_zoom(1.3);
        let (painted, _, pixels) = table.paint((0.0, 50.0), Duration::ZERO);
        assert_eq!(painted, Painted::Complete);
        assert!(pixels == Table::new(1.3).paint((0.0, 50.0), NO_LIMIT).2);
    }

    #[test]
    fn strips_cover_every_cell_once_at_every_zoom() {
        for zoom in [0.05, 0.4, 1.0, 1.37, 5.0] {
            let mut table = Table::new(zoom);
            table.paint((0.0, 0.0), NO_LIMIT);
            let (strips, layout) = (&table.strips, &table.layout);
            let mut seen = std::collections::HashSet::new();
            let whole = (0.0, 0.0, layout.content_width(), layout.content_height());
            for strip in strips.in_area(layout, whole) {
                let ((first_row, last_row), columns) = strips.cells(layout, strip);
                let Some((first, last)) = columns else { continue };
                for cell in (first_row..=last_row).flat_map(|row| (first..=last).map(move |column| (row, column))) {
                    assert!(seen.insert(cell), "{cell:?} twice at {zoom}");
                }
            }
            assert_eq!(seen.len(), 500 * 20, "at {zoom}");
        }
    }

    #[test]
    fn drawing_ahead_makes_the_next_page_ready() {
        let mut table = Table::new(1.0);
        table.paint((0.0, 3000.0), NO_LIMIT);
        let Table { result, formats, style, layout, selection, strips } = &mut table;
        let painter = GridPainter { layout, result, formats, selection, style, freeze_header: true, show_row_numbers: true, alternate_rows: true };
        let mut ahead = 0;
        while strips.draw_ahead(&painter, (0.0, 3000.0, VIEW.0, 3000.0 + VIEW.1), 1.0) {
            ahead += 1;
            assert!(ahead < 200, "it never ends");
        }
        assert!(ahead > 0);
        assert_eq!(table.paint((0.0, 3000.0 + VIEW.1), Duration::ZERO).1, 0);
        assert_eq!(table.paint((0.0, 3000.0 - VIEW.1), Duration::ZERO).1, 0);
    }

    #[test]
    fn what_was_used_longest_ago_makes_room() {
        let mut table = Table::new(5.0);
        for step in 0..200 {
            table.paint((f64::from(step % 5) * 900.0, f64::from(step) * 600.0), NO_LIMIT);
        }
        let bytes: usize = table.strips.kept.values().map(|strip| strip.surface.stride() as usize * strip.surface.height() as usize).sum();
        assert!(bytes <= KEPT_BYTES, "{bytes}");
        assert_eq!(table.paint((4.0 * 900.0, 199.0 * 600.0), NO_LIMIT).1, 0, "the latest are still there");
    }
}
