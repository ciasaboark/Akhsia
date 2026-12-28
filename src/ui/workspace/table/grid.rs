//! Layout, hit testing and drawing of the table grid.
//!
//! Every size is stored at 100% zoom ("base" pixels, where 100% is the base font size) and scaled
//! by one zoom number, so zooming never rebuilds anything and every part of the table scales
//! exactly the same way.

use relm4::gtk::cairo;
use relm4::gtk::pango;

use crate::app_settings::TableTextStylePreference;
use super::CellFormats;
use crate::state::{
    QueryResult, ReportSelection, TextAlignmentV1, column_is_selected, data_cell_is_selected,
    header_cell_is_selected, row_is_selected,
};

/// Height of a data row at 100% zoom.
pub(super) const BASE_ROW_HEIGHT: f64 = 34.0;
/// Height of the header band at 100% zoom, including the column selection strip above the names.
pub(super) const BASE_HEADER_HEIGHT: f64 = 40.0;
/// Height of the strip along the top of the header that selects a whole column.
pub(super) const BASE_GUTTER_HEIGHT: f64 = 6.0;
/// Width of the row selector column at 100% zoom.
pub(super) const BASE_SELECTOR_WIDTH: f64 = 28.0;
/// Space left and right of cell text at 100% zoom.
pub(super) const BASE_CELL_PADDING: f64 = 6.0;
/// Narrowest a column may be made at 100% zoom.
pub(super) const MIN_COLUMN_WIDTH: f64 = 24.0;
/// Shortest a row may be made at 100% zoom.
pub(super) const MIN_ROW_HEIGHT: f64 = 14.0;
/// How close, in screen pixels, the pointer must be to an edge to grab it.
pub(super) const EDGE_GRAB_PX: f64 = 4.0;
/// Smallest and largest zoom, as multiples of 100%.
pub(super) const MIN_ZOOM: f64 = 0.05;
pub(super) const MAX_ZOOM: f64 = 5.0;

/// Which part of the grid a point is over.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum GridHit {
    /// The top-left cell, which selects the whole table.
    Corner,
    /// The strip along the top of a column header, which selects the whole column.
    ColumnStrip(usize),
    HeaderCell(usize),
    /// The row selector at the left of a data row.
    RowSelector(usize),
    DataCell { row: usize, column: usize },
    /// An edge of a column that can be dragged to resize it.
    ColumnEdge { column: usize, left_side: bool },
    /// An edge of a row that can be dragged to resize every body row.
    RowEdge { row: usize, top_side: bool },
    /// The bottom edge of the header band, which can be dragged to resize the header row.
    HeaderEdge,
    Nothing,
}

/// The sizes of every column and row, and where they sit at the current zoom.
#[derive(Clone, Debug)]
pub(super) struct GridLayout {
    zoom: f64,
    row_count: usize,
    /// Column widths at 100% zoom.
    column_widths: Vec<f64>,
    /// Height of every data row at 100% zoom.
    body_row_height: f64,
    /// Height of the header band at 100% zoom.
    header_row_height: f64,
    /// Left edge of each column at the current zoom, plus the right edge of the last one.
    column_edges: Vec<f64>,
    /// Width of the row selector gutter at 100% zoom; wider when it shows row numbers.
    selector_base: f64,
}

impl GridLayout {
    pub(super) fn new(column_widths: Vec<f64>, row_count: usize, zoom: f64) -> Self {
        let mut layout = Self {
            zoom: zoom.clamp(MIN_ZOOM, MAX_ZOOM),
            row_count,
            column_widths,
            body_row_height: BASE_ROW_HEIGHT,
            header_row_height: BASE_HEADER_HEIGHT,
            column_edges: Vec::new(),
            selector_base: BASE_SELECTOR_WIDTH,
        };
        layout.recompute();
        layout
    }

    fn recompute(&mut self) {
        let mut edges = Vec::with_capacity(self.column_widths.len() + 1);
        let mut x = self.selector_width();
        edges.push(x);
        for width in &self.column_widths {
            x += width * self.zoom;
            edges.push(x);
        }
        self.column_edges = edges;
    }

    pub(super) fn zoom(&self) -> f64 {
        self.zoom
    }

    pub(super) fn set_zoom(&mut self, zoom: f64) {
        self.zoom = zoom.clamp(MIN_ZOOM, MAX_ZOOM);
        self.recompute();
    }

    pub(super) fn column_count(&self) -> usize {
        self.column_widths.len()
    }

    pub(super) fn row_count(&self) -> usize {
        self.row_count
    }

    pub(super) fn selector_width(&self) -> f64 {
        self.selector_base * self.zoom
    }

    /// Sets the gutter width at 100% zoom, never narrower than the plain selector.
    pub(super) fn set_selector_base(&mut self, width: f64) {
        self.selector_base = width.max(BASE_SELECTOR_WIDTH);
        self.recompute();
    }

    pub(super) fn header_height(&self) -> f64 {
        self.header_row_height * self.zoom
    }

    pub(super) fn strip_height(&self) -> f64 {
        BASE_GUTTER_HEIGHT * self.zoom
    }

    pub(super) fn padding(&self) -> f64 {
        BASE_CELL_PADDING * self.zoom
    }

    fn default_row_height(&self) -> f64 {
        self.body_row_height * self.zoom
    }

    /// Returns the width of a column at 100% zoom.
    pub(super) fn base_column_width(&self, column: usize) -> f64 {
        self.column_widths.get(column).copied().unwrap_or(0.0)
    }

    /// Returns the widths of all columns at 100% zoom.
    pub(super) fn base_column_widths(&self) -> &[f64] {
        &self.column_widths
    }

    /// Returns the height of the header band and of the data rows, at 100% zoom.
    pub(super) fn base_row_heights(&self) -> (f64, f64) {
        (self.header_row_height, self.body_row_height)
    }

    pub(super) fn restore_sizes(&mut self, widths: Vec<f64>, (header, body): (f64, f64)) {
        if widths.len() == self.column_widths.len() {
            self.column_widths = widths;
        }
        self.header_row_height = header.max(MIN_ROW_HEIGHT);
        self.body_row_height = body.max(MIN_ROW_HEIGHT);
        self.recompute();
    }

    /// Sets the width of a column, given at 100% zoom.
    pub(super) fn set_base_column_width(&mut self, column: usize, width: f64) {
        if let Some(slot) = self.column_widths.get_mut(column) {
            *slot = width.max(MIN_COLUMN_WIDTH);
            self.recompute();
        }
    }

    /// Sets the height of every data row, given at 100% zoom.
    pub(super) fn set_base_body_row_height(&mut self, height: f64) {
        self.body_row_height = height.max(MIN_ROW_HEIGHT);
    }

    /// Sets the height of the header band, given at 100% zoom.
    pub(super) fn set_base_header_height(&mut self, height: f64) {
        self.header_row_height = height.max(MIN_ROW_HEIGHT + BASE_GUTTER_HEIGHT);
    }

    pub(super) fn column_left(&self, column: usize) -> f64 {
        self.column_edges.get(column).copied().unwrap_or_else(|| self.content_width())
    }

    pub(super) fn column_right(&self, column: usize) -> f64 {
        self.column_edges.get(column + 1).copied().unwrap_or_else(|| self.content_width())
    }

    pub(super) fn column_width(&self, column: usize) -> f64 {
        self.column_right(column) - self.column_left(column)
    }

    pub(super) fn row_height(&self, _row: usize) -> f64 {
        self.default_row_height()
    }

    /// Returns the top of a data row.
    pub(super) fn row_top(&self, row: usize) -> f64 {
        self.header_height() + row as f64 * self.default_row_height()
    }

    pub(super) fn row_bottom(&self, row: usize) -> f64 {
        self.row_top(row) + self.row_height(row)
    }

    pub(super) fn content_width(&self) -> f64 {
        self.column_edges.last().copied().unwrap_or_else(|| self.selector_width())
    }

    pub(super) fn content_height(&self) -> f64 {
        self.row_top(self.row_count)
    }

    /// Returns the data row that contains a vertical position.
    pub(super) fn row_at(&self, y: f64) -> Option<usize> {
        if y < self.header_height() || self.row_count == 0 || y >= self.content_height() {
            return None;
        }
        Some((((y - self.header_height()) / self.default_row_height()) as usize).min(self.row_count - 1))
    }

    /// Returns the column that contains a horizontal position.
    pub(super) fn column_at(&self, x: f64) -> Option<usize> {
        if x < self.selector_width() || x >= self.content_width() || self.column_widths.is_empty() {
            return None;
        }
        let position = self.column_edges.partition_point(|edge| *edge <= x);
        Some(position.saturating_sub(1).min(self.column_widths.len() - 1))
    }

    /// Returns the first and last data rows that overlap a vertical range.
    pub(super) fn visible_rows(&self, top: f64, bottom: f64) -> Option<(usize, usize)> {
        if self.row_count == 0 {
            return None;
        }
        let first = self.row_at(top.max(self.header_height())).or_else(|| (top <= self.header_height()).then_some(0))?;
        let last = self.row_at(bottom.min(self.content_height() - 0.001)).unwrap_or(self.row_count - 1);
        (last >= first).then_some((first, last))
    }

    /// Returns the first and last columns that overlap a horizontal range.
    pub(super) fn visible_columns(&self, left: f64, right: f64) -> Option<(usize, usize)> {
        if self.column_widths.is_empty() {
            return None;
        }
        let first = self.column_at(left.max(self.selector_width())).unwrap_or(0);
        let last = self
            .column_at(right.min(self.content_width() - 0.001))
            .unwrap_or(self.column_widths.len() - 1);
        (last >= first).then_some((first, last))
    }

    /// Finds what is at a point of the grid, in content coordinates.
    ///
    /// Edges only count where they can be dragged: along the header, and along a selected column,
    /// a selected row, or the column and row of a selected cell.
    pub(super) fn hit_test(&self, x: f64, y: f64, selection: &[ReportSelection]) -> GridHit {
        let grab = EDGE_GRAB_PX;
        let in_header = y >= 0.0 && y < self.header_height();
        let data_row = self.row_at(y);

        // Column edges.
        if (in_header || data_row.is_some()) && x >= self.selector_width() - grab {
            for column in 0..self.column_count() {
                let (left, right) = (self.column_left(column), self.column_right(column));
                let right_hit = (x - right).abs() <= grab;
                let left_hit = (x - left).abs() <= grab && column > 0 || (column == 0 && (x - left).abs() <= grab);
                let selected = column_has_selection(selection, column);
                if right_hit && (in_header || selected) {
                    return GridHit::ColumnEdge { column, left_side: false };
                }
                if left_hit && selected && !in_header {
                    return GridHit::ColumnEdge { column, left_side: true };
                }
                if left_hit && selected && in_header {
                    return GridHit::ColumnEdge { column, left_side: true };
                }
            }
        }
        // The bottom edge of the header band.
        if x >= 0.0 && x < self.content_width() && (y - self.header_height()).abs() <= grab {
            return GridHit::HeaderEdge;
        }
        // Row edges, along the row selector always and along selected rows and cells. An edge is
        // shared by two rows, so look at the row on each side of the pointer.
        if x >= 0.0 && x < self.content_width() && y >= self.header_height() - grab {
            let in_selector = x < self.selector_width();
            let candidates = [self.row_at(y - grab), self.row_at(y + grab)];
            for (index, candidate) in candidates.iter().enumerate() {
                let Some(row) = *candidate else { continue };
                if index == 1 && candidates[0] == Some(row) {
                    continue;
                }
                let selected = row_has_selection(selection, row);
                if (selected || in_selector) && (y - self.row_bottom(row)).abs() <= grab {
                    return GridHit::RowEdge { row, top_side: false };
                }
                if selected && row > 0 && (y - self.row_top(row)).abs() <= grab {
                    return GridHit::RowEdge { row, top_side: true };
                }
            }
        }
        self.cell_at(x, y)
    }

    /// Finds the cell, heading or selector at a point, also where an edge could be dragged.
    pub(super) fn cell_at(&self, x: f64, y: f64) -> GridHit {
        if y >= 0.0 && y < self.header_height() {
            if x < self.selector_width() {
                return GridHit::Corner;
            }
            let Some(column) = self.column_at(x) else { return GridHit::Nothing };
            return if y < self.strip_height() { GridHit::ColumnStrip(column) } else { GridHit::HeaderCell(column) };
        }
        let Some(row) = self.row_at(y) else { return GridHit::Nothing };
        if x < self.selector_width() {
            return GridHit::RowSelector(row);
        }
        match self.column_at(x) {
            Some(column) => GridHit::DataCell { row, column },
            None => GridHit::Nothing,
        }
    }
}

/// Returns whether anything selected includes a column, so its edges can be dragged.
fn column_has_selection(selection: &[ReportSelection], column: usize) -> bool {
    column_is_selected(selection, column)
        || header_cell_is_selected(selection, 0, column)
        || selection.iter().any(|item| matches!(item, ReportSelection::DataCell { column: selected, .. } if *selected == column))
}

/// Returns whether anything selected includes a row, so its edges can be dragged.
fn row_has_selection(selection: &[ReportSelection], row: usize) -> bool {
    row_is_selected(selection, row)
        || selection.iter().any(|item| matches!(item, ReportSelection::DataCell { row: selected, .. } if *selected == row))
}

/// Colors and fonts the grid is drawn with.
#[derive(Clone)]
pub(super) struct GridStyle {
    pub(super) foreground: (f64, f64, f64, f64),
    pub(super) background: (f64, f64, f64, f64),
    pub(super) selected_background: (f64, f64, f64, f64),
    pub(super) selected_foreground: (f64, f64, f64, f64),
    pub(super) header_selected_background: (f64, f64, f64, f64),
    pub(super) header_selected_foreground: (f64, f64, f64, f64),
    /// The font at 100% zoom.
    pub(super) base_font: pango::FontDescription,
    pub(super) header_style: Option<StyleOverride>,
    pub(super) body_style: Option<StyleOverride>,
}

/// A user's custom text style for the header or the body.
#[derive(Clone)]
pub(super) struct StyleOverride {
    pub(super) font_size_pt: Option<f64>,
    pub(super) font_family: Option<String>,
    pub(super) bold: bool,
    pub(super) italic: bool,
    pub(super) underline: bool,
    pub(super) text_color: (f64, f64, f64, f64),
    pub(super) background: (f64, f64, f64, f64),
    pub(super) alignment: TextAlignmentV1,
}

/// Parses a CSS hex color such as `#aabbcc` into floating point channels.
pub(super) fn parse_hex_color(value: &str) -> Option<(f64, f64, f64, f64)> {
    let hex = value.trim().strip_prefix('#')?;
    let channel = |range: std::ops::Range<usize>| u8::from_str_radix(hex.get(range)?, 16).ok().map(|v| f64::from(v) / 255.0);
    match hex.len() {
        6 => Some((channel(0..2)?, channel(2..4)?, channel(4..6)?, 1.0)),
        8 => Some((channel(0..2)?, channel(2..4)?, channel(4..6)?, channel(6..8)?)),
        3 => {
            let nibble = |i: usize| u8::from_str_radix(hex.get(i..i + 1)?, 16).ok().map(|v| f64::from(v * 17) / 255.0);
            Some((nibble(0)?, nibble(1)?, nibble(2)?, 1.0))
        }
        _ => None,
    }
}

/// Builds the override for a custom text style, when one is switched on.
pub(super) fn style_override(preference: &TableTextStylePreference) -> Option<StyleOverride> {
    if !preference.enabled {
        return None;
    }
    let style = &preference.style;
    Some(StyleOverride {
        font_size_pt: style.size_pt.filter(|value| value.is_finite() && *value > 0.0),
        font_family: style.font_family.clone().filter(|name| !name.trim().is_empty()),
        bold: style.bold,
        italic: style.italic,
        underline: style.underline,
        text_color: parse_hex_color(&style.text_color).unwrap_or((0.07, 0.07, 0.07, 1.0)),
        background: parse_hex_color(&style.background_color).unwrap_or((1.0, 1.0, 1.0, 1.0)),
        alignment: style.alignment,
    })
}

/// How the text in the body of the table is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BodyText {
    Drawn,
    /// As bars about as long as the text, which takes next to no time.
    Bars,
}

/// Text smaller than this, in pixels, cannot be read, and is always drawn as bars.
const SMALLEST_TEXT_PX: f64 = 3.5;
/// How wide a character is taken to be when its text is drawn as a bar, and how high the bar is, as shares of the font
/// size.
const BAR_CHARACTER: (f64, f64) = (0.52, 0.5);
/// How dark a bar is next to the text it stands for.
const BAR_OPACITY: f64 = 0.28;

/// Sets how text looks in the table: smoothed in grey, which keeps it free of color fringes, and with its shapes and
/// distances as they are, so that they are the same at every zoom.
pub(super) fn use_table_text(cr: &cairo::Context) {
    if let Ok(mut options) = cairo::FontOptions::new() {
        options.set_antialias(cairo::Antialias::Gray);
        options.set_hint_style(cairo::HintStyle::None);
        options.set_hint_metrics(cairo::HintMetrics::Off);
        cr.set_font_options(&options);
    }
}

/// Draws the text of cells that share a font, which is set up once for all of them.
struct TextPen {
    layout: pango::Layout,
    padding: f64,
    /// The size of the font in pixels.
    size: f64,
    text: BodyText,
}

/// Everything needed to draw the grid once.
#[derive(Clone, Copy)]
pub(super) struct GridPainter<'a> {
    pub(super) layout: &'a GridLayout,
    pub(super) result: &'a QueryResult,
    pub(super) formats: &'a CellFormats,
    pub(super) selection: &'a [ReportSelection],
    pub(super) style: &'a GridStyle,
    /// Keep the header band at the top of the view while rows scroll under it.
    pub(super) freeze_header: bool,
    /// Show each row's number in the gutter instead of the plain selector mark.
    pub(super) show_row_numbers: bool,
    /// Give every second body row a slightly different background.
    pub(super) alternate_rows: bool,
}

/// Returns the background for the alternate rows: the base color nudged a little toward black when
/// it is light and toward white when it is dark, so the stripe reads in the light and dark themes
/// and on any background color the user chose.
pub(super) fn alternate_shade(base: (f64, f64, f64, f64)) -> (f64, f64, f64, f64) {
    let luminance = 0.2126 * base.0 + 0.7152 * base.1 + 0.0722 * base.2;
    let (target, amount) = if luminance > 0.5 { (0.0, 0.03) } else { (1.0, 0.045) };
    let mix = |channel: f64| channel + (target - channel) * amount;
    (mix(base.0), mix(base.1), mix(base.2), base.3)
}

impl GridPainter<'_> {
    /// The header band where it is in `view`, given as left, top, right and bottom in content coordinates. It is drawn
    /// after the body, so that a frozen one covers the rows scrolling under it.
    pub(super) fn draw_header_band(&self, cr: &cairo::Context, (left, top, right, bottom): (f64, f64, f64, f64)) {
        let header_top = if self.freeze_header { top.max(0.0) } else { 0.0 };
        if header_top <= bottom && self.layout.header_height() + header_top >= top {
            let _ = cr.save();
            cr.translate(0.0, header_top);
            self.draw_header(cr, &self.pen(cr, true, BodyText::Drawn), left, right);
            let _ = cr.restore();
        }
    }

    /// Draws some rows of the gutter, or of the columns given. The context's origin is the content's origin.
    pub(super) fn draw_body(&self, cr: &cairo::Context, (first_row, last_row): (usize, usize), columns: Option<(usize, usize)>, text: BodyText) {
        let layout = self.layout;
        let pen = self.pen(cr, false, text);
        let Some((first, last)) = columns else {
            for row in first_row..=last_row {
                self.draw_selector_cell(cr, &pen, row, layout.row_top(row), layout.row_height(row));
            }
            return;
        };
        let (left, right) = (layout.column_left(first), layout.column_right(last));
        let custom = self.style.body_style.as_ref();
        let (background, foreground) = custom.map_or((self.style.background, self.style.foreground), |custom| (custom.background, custom.text_color));
        let alignment = custom.map_or(TextAlignmentV1::Left, |custom| custom.alignment);
        // Every second row is a little different, whatever the base color is; a selected cell keeps the selection color.
        for row in first_row..=last_row {
            let shade = if self.alternate_rows && row % 2 == 1 { alternate_shade(background) } else { background };
            self.fill(cr, (left, layout.row_top(row), right - left, layout.row_height(row)), shade);
        }
        for row in first_row..=last_row {
            let (top, height) = (layout.row_top(row), layout.row_height(row));
            for column in first..=last {
                let rect = (layout.column_left(column), top, layout.column_width(column), height);
                let selected = !self.selection.is_empty()
                    && (data_cell_is_selected(self.selection, row, column) || column_is_selected(self.selection, column));
                if selected {
                    self.fill(cr, rect, self.style.selected_background);
                }
                let color = if selected { self.style.selected_foreground } else { foreground };
                pen.draw(cr, rect, &cell_text(self.result, self.formats, row, column), color, alignment);
            }
        }
        // The faint lines along the right of every column and the bottom of every row.
        let (top, bottom) = (layout.row_top(first_row), layout.row_bottom(last_row));
        for column in first..=last {
            let x = layout.column_right(column).round() - 0.5;
            cr.move_to(x, top);
            cr.line_to(x, bottom);
        }
        for row in first_row..=last_row {
            let y = layout.row_bottom(row).round() - 0.5;
            cr.move_to(left, y);
            cr.line_to(right, y);
        }
        self.stroke_lines(cr);
    }

    /// Sets up the drawing of text in the font of the header or of the body.
    fn pen(&self, cr: &cairo::Context, header: bool, text: BodyText) -> TextPen {
        let layout = pangocairo::functions::create_layout(cr);
        layout.set_single_paragraph_mode(true);
        // Long text wraps onto as many lines as the row has room for; the last one is cut off
        // with an ellipsis.
        layout.set_wrap(pango::WrapMode::WordChar);
        layout.set_ellipsize(pango::EllipsizeMode::End);
        let (font, underline) = text_font(self.style, header, self.layout.zoom());
        layout.set_font_description(Some(&font));
        if underline {
            let attributes = pango::AttrList::new();
            attributes.insert(pango::AttrInt::new_underline(pango::Underline::Single));
            layout.set_attributes(Some(&attributes));
        }
        let size = f64::from(font.size()) / f64::from(pango::SCALE) * if font.is_size_absolute() { 1.0 } else { 96.0 / 72.0 };
        // A font without a size gets the usual one.
        let size = if size > 0.0 { size } else { 13.0 * self.layout.zoom() };
        let text = if size * cr.matrix().yy() < SMALLEST_TEXT_PX { BodyText::Bars } else { text };
        TextPen { layout, padding: self.layout.padding(), size, text }
    }

    fn draw_header(&self, cr: &cairo::Context, text: &TextPen, left: f64, right: f64) {
        let layout = self.layout;
        let header_height = layout.header_height();
        let style = self.style;
        // An opaque base under the band's translucent tints, so rows scrolling under a frozen
        // header never show through, whatever color the header is given.
        self.fill(cr, (0.0, 0.0, layout.content_width(), header_height), (style.background.0, style.background.1, style.background.2, 1.0));
        // The corner cell selects everything.
        let all = self.selection.iter().any(|item| matches!(item, ReportSelection::All | ReportSelection::AllWithHeaders));
        let corner_selected = matches!(self.selection.first(), Some(ReportSelection::AllWithHeaders)) && all;
        self.fill(cr, (0.0, 0.0, layout.selector_width(), header_height), if corner_selected { style.header_selected_background } else { with_alpha(style.foreground, 0.04) });
        self.pen(cr, false, BodyText::Drawn).draw(cr, (0.0, 0.0, layout.selector_width(), header_height), "◢", with_alpha(if corner_selected { style.header_selected_foreground } else { style.foreground }, 0.55), TextAlignmentV1::Center);
        self.border(cr, (0.0, 0.0, layout.selector_width(), header_height));

        let Some((first, last)) = layout.visible_columns(left, right) else { return };
        for column in first..=last {
            let name = self.result.columns.get(column).map_or("", |c| c.name.as_str());
            let (x, width) = (layout.column_left(column), layout.column_width(column));
            let header_selected = header_cell_is_selected(self.selection, 0, column) || column_is_selected(self.selection, column) || matches!(self.selection.first(), Some(ReportSelection::AllWithHeaders));
            let (background, foreground) = match (&style.header_style, header_selected) {
                (_, true) => (style.header_selected_background, style.header_selected_foreground),
                (Some(custom), false) => (custom.background, custom.text_color),
                (None, false) => (with_alpha(style.foreground, 0.04), style.foreground),
            };
            self.fill(cr, (x, 0.0, width, header_height), background);
            // The strip along the top that selects the whole column.
            self.fill(cr, (x, 0.0, width, layout.strip_height()), if column_is_selected(self.selection, column) { style.header_selected_background } else { with_alpha(style.foreground, 0.14) });
            let alignment = style.header_style.as_ref().map_or(TextAlignmentV1::Left, |custom| custom.alignment);
            text.draw(cr, (x, layout.strip_height(), width, header_height - layout.strip_height()), name, foreground, alignment);
            self.border(cr, (x, 0.0, width, header_height));
        }
    }

    fn draw_selector_cell(&self, cr: &cairo::Context, text: &TextPen, row: usize, top: f64, height: f64) {
        let selected = row_is_selected(self.selection, row);
        let layout = self.layout;
        let rect = (0.0, top, layout.selector_width(), height);
        self.fill(cr, rect, if selected { self.style.selected_background } else { with_alpha(self.style.foreground, 0.04) });
        let (label, alignment) = if self.show_row_numbers {
            (crate::locale_format::format_count(row + 1), TextAlignmentV1::Right)
        } else {
            ("›".to_string(), TextAlignmentV1::Center)
        };
        let color = if selected { self.style.selected_foreground } else { with_alpha(self.style.foreground, 0.55) };
        text.draw(cr, rect, &label, color, alignment);
        self.border(cr, rect);
    }

    fn fill(&self, cr: &cairo::Context, (x, y, width, height): (f64, f64, f64, f64), color: (f64, f64, f64, f64)) {
        cr.set_source_rgba(color.0, color.1, color.2, color.3);
        cr.rectangle(x, y, width, height);
        let _ = cr.fill();
    }

    /// Draws the faint line along the right and bottom of a cell.
    fn border(&self, cr: &cairo::Context, (x, y, width, height): (f64, f64, f64, f64)) {
        cr.move_to((x + width).round() - 0.5, y);
        cr.line_to((x + width).round() - 0.5, y + height);
        cr.move_to(x, (y + height).round() - 0.5);
        cr.line_to(x + width, (y + height).round() - 0.5);
        self.stroke_lines(cr);
    }

    fn stroke_lines(&self, cr: &cairo::Context) {
        let color = with_alpha(self.style.foreground, 0.14);
        cr.set_source_rgba(color.0, color.1, color.2, color.3);
        cr.set_line_width(1.0);
        let _ = cr.stroke();
    }
}

impl TextPen {
    /// Draws text in a cell, vertically centered.
    fn draw(
        &self,
        cr: &cairo::Context,
        (x, y, width, height): (f64, f64, f64, f64),
        text: &str,
        color: (f64, f64, f64, f64),
        alignment: TextAlignmentV1,
    ) {
        if text.is_empty() || width <= 1.0 {
            return;
        }
        let padding = self.padding;
        let inner = (width - 2.0 * padding).max(1.0);
        if self.text == BodyText::Bars {
            let character = (self.size * BAR_CHARACTER.0).max(0.1);
            let characters = text.chars().take((inner / character).ceil() as usize).count();
            let long = (characters as f64 * character).min(inner);
            let high = (self.size * BAR_CHARACTER.1).min(height);
            let left = match alignment {
                TextAlignmentV1::Left => 0.0,
                TextAlignmentV1::Center => (inner - long) / 2.0,
                TextAlignmentV1::Right => inner - long,
            };
            cr.set_source_rgba(color.0, color.1, color.2, color.3 * BAR_OPACITY);
            cr.rectangle(x + padding + left, y + (height - high) / 2.0, long, high);
            let _ = cr.fill();
            return;
        }
        let layout = &self.layout;
        layout.set_text(text);
        layout.set_width((inner * f64::from(pango::SCALE)) as i32);
        // At least one line is always shown, however short the row.
        let vertical_padding = padding / 3.0;
        layout.set_height(((height - 2.0 * vertical_padding).max(1.0) * f64::from(pango::SCALE)) as i32);
        layout.set_alignment(match alignment {
            TextAlignmentV1::Left => pango::Alignment::Left,
            TextAlignmentV1::Center => pango::Alignment::Center,
            TextAlignmentV1::Right => pango::Alignment::Right,
        });
        let (ink, logical) = layout.pixel_extents();
        let offset = ((height - f64::from(logical.height())) / 2.0).max(0.0);
        // Only text that would leave the cell is clipped, which costs about as much as drawing it does.
        let overflows = padding + f64::from(ink.x()) < 0.0
            || padding + f64::from(ink.x() + ink.width()) > width
            || offset + f64::from(ink.y()) < 0.0
            || offset + f64::from(ink.y() + ink.height()) > height;
        if overflows {
            let _ = cr.save();
            cr.rectangle(x, y, width, height);
            cr.clip();
        }
        cr.set_source_rgba(color.0, color.1, color.2, color.3);
        cr.move_to(x + padding, y + offset);
        pangocairo::functions::show_layout(cr, layout);
        if overflows {
            let _ = cr.restore();
        } else {
            cr.new_path();
        }
    }
}

/// Builds the font text is drawn in at a zoom, and whether it is underlined.
fn text_font(style: &GridStyle, header: bool, zoom: f64) -> (pango::FontDescription, bool) {
    let custom = if header { style.header_style.as_ref() } else { style.body_style.as_ref() };
    let mut font = style.base_font.clone();
    if let Some(custom) = custom {
        if let Some(family) = &custom.font_family {
            font.set_family(family);
        }
        if let Some(points) = custom.font_size_pt {
            font.set_absolute_size(points * 96.0 / 72.0 * f64::from(pango::SCALE));
        }
        if custom.italic {
            font.set_style(pango::Style::Italic);
        }
        if custom.bold {
            font.set_weight(pango::Weight::Bold);
        }
    }
    if header && custom.is_none_or(|custom| !custom.bold) {
        font.set_weight(pango::Weight::Bold);
    }
    // Scale the font by the zoom, whether its size is given in points or in pixels.
    let size = font.size() as f64;
    if font.is_size_absolute() {
        font.set_absolute_size(size * zoom);
    } else {
        font.set_size((size * zoom).round().max(1.0) as i32);
    }
    (font, custom.is_some_and(|custom| custom.underline))
}

/// The text a data cell shows.
fn cell_text(result: &QueryResult, formats: &CellFormats, row: usize, column: usize) -> String {
    result
        .rows
        .get(row)
        .and_then(|r| r.values.get(column))
        .map_or_else(String::new, |cell| formats.text(cell, column).into_owned())
}

/// The widest a fitted column may be at 100% zoom.
const MAX_FIT_COLUMN_WIDTH: f64 = 2000.0;

/// Returns the width, at 100% zoom, a column needs to show its header and its sampled data cells
/// on a single line. The same rows are sampled as for the row heights and the first column sizing.
pub(super) fn fit_column_width(result: &QueryResult, formats: &CellFormats, style: &GridStyle, column: usize) -> Option<f64> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let cr = cairo::Context::new(&surface).ok()?;
    let text_layout = pangocairo::functions::create_layout(&cr);
    text_layout.set_single_paragraph_mode(true);
    text_layout.set_width(-1);
    let mut widest = 0.0_f64;
    let mut measure = |text: &str, header: bool| {
        if text.is_empty() {
            return;
        }
        let (font, underline) = text_font(style, header, 1.0);
        text_layout.set_font_description(Some(&font));
        let attributes = pango::AttrList::new();
        if underline {
            attributes.insert(pango::AttrInt::new_underline(pango::Underline::Single));
        }
        text_layout.set_attributes(Some(&attributes));
        text_layout.set_text(text);
        widest = widest.max(f64::from(text_layout.pixel_extents().1.width()));
    };
    measure(&result.columns.get(column)?.name, true);
    for row in super::sampled_row_indices(result.rows.len()) {
        measure(&cell_text(result, formats, row, column), false);
    }
    // The padding on both sides, and a little slack for rounding.
    Some((widest + 2.0 * BASE_CELL_PADDING + 2.0).clamp(MIN_COLUMN_WIDTH, MAX_FIT_COLUMN_WIDTH))
}

/// Returns the gutter width, at 100% zoom, that holds the largest row number as the user's locale
/// writes it, such as `1,234,567` or `1.234.567`.
pub(super) fn row_number_gutter_width(style: &GridStyle, row_count: usize) -> f64 {
    let measured = (|| {
        let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
        let cr = cairo::Context::new(&surface).ok()?;
        let text_layout = pangocairo::functions::create_layout(&cr);
        text_layout.set_single_paragraph_mode(true);
        text_layout.set_width(-1);
        let (font, _) = text_font(style, false, 1.0);
        text_layout.set_font_description(Some(&font));
        text_layout.set_text(&crate::locale_format::format_count(row_count.max(1)));
        Some(f64::from(text_layout.pixel_extents().1.width()))
    })();
    // The padding on both sides, and a little slack for rounding.
    measured.map_or(BASE_SELECTOR_WIDTH, |width| width + 2.0 * BASE_CELL_PADDING + 2.0).max(BASE_SELECTOR_WIDTH)
}

/// The tallest a fitted row may be at 100% zoom.
const MAX_FIT_ROW_HEIGHT: f64 = 600.0;

/// Returns the height, at 100% zoom, a row needs to show its text in full at the columns'
/// current widths: every header name for the header band, or the sampled data cells for the body
/// rows. The same rows are sampled as when the column widths were first fitted.
pub(super) fn fit_row_height(layout: &GridLayout, result: &QueryResult, formats: &CellFormats, style: &GridStyle, header: bool) -> Option<f64> {
    let surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 1, 1).ok()?;
    let cr = cairo::Context::new(&surface).ok()?;
    let text_layout = pangocairo::functions::create_layout(&cr);
    text_layout.set_single_paragraph_mode(true);
    text_layout.set_wrap(pango::WrapMode::WordChar);
    let (font, underline) = text_font(style, header, 1.0);
    text_layout.set_font_description(Some(&font));
    let attributes = pango::AttrList::new();
    if underline {
        attributes.insert(pango::AttrInt::new_underline(pango::Underline::Single));
    }
    text_layout.set_attributes(Some(&attributes));
    let mut tallest = 0.0_f64;
    let mut measure = |text: &str, column: usize| {
        if text.is_empty() {
            return;
        }
        let width = (layout.base_column_width(column) - 2.0 * BASE_CELL_PADDING).max(1.0);
        text_layout.set_width((width * f64::from(pango::SCALE)) as i32);
        text_layout.set_text(text);
        tallest = tallest.max(f64::from(text_layout.pixel_extents().1.height()));
    };
    if header {
        for (column, info) in result.columns.iter().enumerate() {
            measure(&info.name, column);
        }
    } else {
        for row in super::sampled_row_indices(result.rows.len()) {
            for column in 0..result.columns.len() {
                measure(&cell_text(result, formats, row, column), column);
            }
        }
    }
    // The same breathing room the drawing leaves above and below the text.
    let padding = 2.0 * BASE_CELL_PADDING / 3.0 + 2.0;
    let strip = if header { BASE_GUTTER_HEIGHT } else { 0.0 };
    Some((tallest + 2.0 * padding + strip).clamp(MIN_ROW_HEIGHT + strip, MAX_FIT_ROW_HEIGHT))
}

fn with_alpha(color: (f64, f64, f64, f64), alpha: f64) -> (f64, f64, f64, f64) {
    (color.0, color.1, color.2, color.3 * alpha)
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::app_settings::NullDisplayMode;

    fn layout(zoom: f64) -> GridLayout {
        GridLayout::new(vec![100.0, 50.0, 80.0], 1000, zoom)
    }

    pub(in crate::ui::workspace::table) fn fitting_fixture() -> (QueryResult, GridStyle) {
        use crate::state::{ResultCell, ResultColumn, ResultRow};
        let result = QueryResult {
            columns: vec![ResultColumn::new(String::from("note"), None)],
            rows: vec![ResultRow { values: vec![ResultCell::value(String::from("This is a longer value that takes up some space"))] }].into(),
            row_count: 1,
        };
        let style = GridStyle {
            foreground: (0.0, 0.0, 0.0, 1.0),
            background: (1.0, 1.0, 1.0, 1.0),
            selected_background: (0.0, 0.0, 0.0, 1.0),
            selected_foreground: (0.0, 0.0, 0.0, 1.0),
            header_selected_background: (0.0, 0.0, 0.0, 1.0),
            header_selected_foreground: (0.0, 0.0, 0.0, 1.0),
            base_font: pango::FontDescription::from_string("Sans 10"),
            header_style: None,
            body_style: None,
        };
        (result, style)
    }

    #[test]
    fn a_column_fits_its_content_on_one_line_and_rows_fit_the_wrapped_text() {
        let (result, style) = fitting_fixture();
        let formats = CellFormats::for_null_display(&result, NullDisplayMode::Blank);
        let width = fit_column_width(&result, &formats, &style, 0).unwrap();
        assert!(width > 150.0, "the long text needs a wide column, got {width}");
        let wide = GridLayout::new(vec![width], 1, 1.0);
        let narrow = GridLayout::new(vec![80.0], 1, 1.0);
        let one_line = fit_row_height(&wide, &result, &formats, &style, false).unwrap();
        let wrapped = fit_row_height(&narrow, &result, &formats, &style, false).unwrap();
        assert!(wrapped > one_line * 1.5, "narrowing the column makes the rows taller: {one_line} vs {wrapped}");
    }

    #[test]
    fn every_size_scales_with_the_zoom() {
        let (one, two) = (layout(1.0), layout(2.0));
        assert_eq!(two.content_width(), one.content_width() * 2.0);
        assert_eq!(two.content_height(), one.content_height() * 2.0);
        assert_eq!(two.column_left(2), one.column_left(2) * 2.0);
        assert_eq!(two.row_top(500), one.row_top(500) * 2.0);
        assert_eq!(two.header_height(), one.header_height() * 2.0);
    }

    #[test]
    fn resizing_rows_changes_every_body_row_and_the_header_separately() {
        let mut grid = layout(1.0);
        let header = grid.header_height();
        grid.set_base_body_row_height(BASE_ROW_HEIGHT + 20.0);
        assert_eq!(grid.row_top(10), header + 10.0 * (BASE_ROW_HEIGHT + 20.0));
        assert_eq!(grid.header_height(), header, "the header keeps its own height");
        assert_eq!(grid.row_at(grid.row_top(3) + 40.0), Some(3));
        assert_eq!(grid.content_height(), grid.row_top(1000));
        grid.set_base_header_height(60.0);
        assert_eq!(grid.row_top(0), 60.0);
        grid.set_base_body_row_height(1.0);
        assert_eq!(grid.row_height(0), MIN_ROW_HEIGHT);
    }

    #[test]
    fn rows_and_columns_are_found_from_positions() {
        let grid = layout(1.0);
        assert_eq!(grid.column_at(BASE_SELECTOR_WIDTH + 10.0), Some(0));
        assert_eq!(grid.column_at(BASE_SELECTOR_WIDTH + 100.0), Some(1));
        assert_eq!(grid.column_at(2.0), None, "the selector is not a column");
        assert_eq!(grid.row_at(grid.header_height() - 1.0), None);
        assert_eq!(grid.row_at(grid.header_height() + 1.0), Some(0));
        assert_eq!(grid.visible_rows(0.0, grid.header_height() + 3.5 * BASE_ROW_HEIGHT), Some((0, 3)));
    }

    #[test]
    fn column_widths_never_go_below_the_minimum() {
        let mut grid = layout(1.0);
        grid.set_base_column_width(1, 3.0);
        assert_eq!(grid.base_column_width(1), MIN_COLUMN_WIDTH);
    }

    #[test]
    fn hit_testing_finds_corner_strip_header_selector_and_cells() {
        let grid = layout(1.0);
        let none: &[ReportSelection] = &[];
        let x = BASE_SELECTOR_WIDTH + 20.0;
        assert_eq!(grid.hit_test(5.0, 5.0, none), GridHit::Corner);
        assert_eq!(grid.hit_test(x, 2.0, none), GridHit::ColumnStrip(0));
        assert_eq!(grid.hit_test(x, 20.0, none), GridHit::HeaderCell(0));
        assert_eq!(grid.hit_test(10.0, grid.header_height() + 5.0, none), GridHit::RowSelector(0));
        assert_eq!(grid.hit_test(x, grid.header_height() + 40.0, none), GridHit::DataCell { row: 1, column: 0 });
    }

    #[test]
    fn column_edges_can_be_grabbed_on_the_header_and_on_selected_columns_only() {
        let grid = layout(1.0);
        let edge = grid.column_right(0);
        let below = grid.header_height() + 50.0;
        let none: &[ReportSelection] = &[];
        assert_eq!(grid.hit_test(edge, 20.0, none), GridHit::ColumnEdge { column: 0, left_side: false });
        // In the data area the edge is only live when that column has a selection.
        assert!(!matches!(grid.hit_test(edge, below, none), GridHit::ColumnEdge { .. }));
        let column = [ReportSelection::Column { column: 0 }];
        assert_eq!(grid.hit_test(edge, below, &column), GridHit::ColumnEdge { column: 0, left_side: false });
        // A single selected cell makes the edges of its column live too.
        let cell = [ReportSelection::DataCell { row: 1, column: 0 }];
        assert_eq!(grid.hit_test(edge, below, &cell), GridHit::ColumnEdge { column: 0, left_side: false });
        // The left edge of a selected column resizes that column from the left.
        let left = grid.column_left(1);
        let second = [ReportSelection::Column { column: 1 }];
        assert_eq!(grid.hit_test(left + 1.0, below, &second), GridHit::ColumnEdge { column: 1, left_side: true });
    }

    #[test]
    fn row_edges_can_be_grabbed_on_selected_rows_and_the_selector() {
        let grid = layout(1.0);
        let bottom = grid.row_bottom(2);
        let none: &[ReportSelection] = &[];
        let x = BASE_SELECTOR_WIDTH + 30.0;
        assert_eq!(grid.hit_test(5.0, bottom, none), GridHit::RowEdge { row: 2, top_side: false });
        assert!(!matches!(grid.hit_test(x, bottom, none), GridHit::RowEdge { .. }));
        let row = [ReportSelection::Row { row: 2 }];
        assert_eq!(grid.hit_test(x, bottom, &row), GridHit::RowEdge { row: 2, top_side: false });
        let cell = [ReportSelection::DataCell { row: 2, column: 1 }];
        assert_eq!(grid.hit_test(x, bottom, &cell), GridHit::RowEdge { row: 2, top_side: false });
    }

    #[test]
    fn the_header_bottom_edge_can_always_be_grabbed() {
        let grid = layout(1.0);
        let none: &[ReportSelection] = &[];
        let x = BASE_SELECTOR_WIDTH + 30.0;
        assert_eq!(grid.hit_test(x, grid.header_height(), none), GridHit::HeaderEdge);
        assert_eq!(grid.hit_test(5.0, grid.header_height(), none), GridHit::HeaderEdge);
    }

    #[test]
    fn the_alternate_row_color_differs_a_little_from_any_base_in_the_right_direction() {
        let luminance = |c: (f64, f64, f64, f64)| 0.2126 * c.0 + 0.7152 * c.1 + 0.0722 * c.2;
        // The light theme: white becomes a light grey.
        let light = alternate_shade((1.0, 1.0, 1.0, 1.0));
        assert!(luminance(light) < 1.0 && luminance(light) > 0.9, "{light:?}");
        // The dark theme: a near-black background becomes a little lighter.
        let dark_base = (0.14, 0.14, 0.15, 1.0);
        let dark = alternate_shade(dark_base);
        assert!(luminance(dark) > luminance(dark_base) && luminance(dark) < 0.35, "{dark:?}");
        // A custom background of any kind: light ones get darker, dark ones get lighter.
        for base in [(0.9, 0.95, 0.8, 1.0), (1.0, 0.9, 0.9, 1.0), (0.1, 0.2, 0.5, 1.0), (0.0, 0.0, 0.0, 1.0)] {
            let shaded = alternate_shade(base);
            assert_ne!(shaded, base);
            if luminance(base) > 0.5 {
                assert!(luminance(shaded) < luminance(base));
            } else {
                assert!(luminance(shaded) > luminance(base));
            }
            assert_eq!(shaded.3, base.3, "the opacity is kept");
        }
    }

    #[test]
    fn colors_parse_from_hex() {
        assert_eq!(parse_hex_color("#ff0000"), Some((1.0, 0.0, 0.0, 1.0)));
        assert_eq!(parse_hex_color("#f00"), Some((1.0, 0.0, 0.0, 1.0)));
        assert_eq!(parse_hex_color("nonsense"), None);
    }

    #[test]
    fn the_row_number_gutter_grows_with_the_largest_row_number() {
        let (_, style) = fitting_fixture();
        let small = row_number_gutter_width(&style, 9);
        let large = row_number_gutter_width(&style, 90_000_000);
        assert!(small >= BASE_SELECTOR_WIDTH, "The gutter is never narrower than the plain selector.");
        assert!(large > small, "More digits need a wider gutter.");
        let mut grid = GridLayout::new(vec![100.0], 90_000_000, 2.0);
        let before = grid.column_left(0);
        grid.set_selector_base(large);
        assert!((grid.selector_width() - large * 2.0).abs() < 1e-9);
        assert!(grid.column_left(0) > before, "The columns move right when the gutter widens.");
    }

    fn paint_header_test(freeze_header: bool) -> (u8, u8) {
        use crate::state::{QueryResult, ResultCell, ResultColumn, ResultRow};
        let result = QueryResult {
            columns: vec![ResultColumn::new("a".to_string(), None)],
            rows: (0..100).map(|row| ResultRow { values: vec![ResultCell::value(row.to_string())] }).collect(),
            row_count: 100,
        };
        let grid = GridLayout::new(vec![100.0], 100, 1.0);
        let style = GridStyle {
            foreground: (0.0, 0.0, 0.0, 1.0),
            background: (1.0, 1.0, 1.0, 1.0),
            selected_background: (1.0, 1.0, 0.0, 1.0),
            selected_foreground: (0.0, 0.0, 0.0, 1.0),
            header_selected_background: (0.0, 0.0, 1.0, 1.0),
            header_selected_foreground: (1.0, 1.0, 1.0, 1.0),
            base_font: pango::FontDescription::new(),
            header_style: None,
            body_style: None,
        };
        // Selecting the column paints its header blue, so the header is easy to find in the pixels.
        let selection = [ReportSelection::Column { column: 0 }];
        let painter = GridPainter {
            layout: &grid,
            result: &result,
            formats: &CellFormats::for_null_display(&result, NullDisplayMode::LiteralNull),
            selection: &selection,
            style: &style,
            freeze_header,
            show_row_numbers: false,
            alternate_rows: false,
        };
        // The view starts 500 pixels down the grid, so only a frozen header is in it.
        let mut surface = cairo::ImageSurface::create(cairo::Format::ARgb32, 200, 100).expect("surface");
        {
            let cr = cairo::Context::new(&surface).expect("context");
            cr.translate(0.0, -500.0);
            let view = (0.0, 500.0, 200.0, 600.0);
            super::super::strips::Strips::default().paint(&painter, &cr, view, 1.0);
            painter.draw_header_band(&cr, view);
        }
        surface.flush();
        let stride = surface.stride() as usize;
        let data = surface.data().expect("pixels");
        // A point inside the first column's header, below the selection strip.
        let at = 20 * stride + 60 * 4;
        // Premultiplied BGRA: blue and red channels.
        (data[at], data[at + 2])
    }

    #[test]
    fn a_frozen_header_stays_at_the_top_of_the_view_and_an_unfrozen_one_scrolls_away() {
        let (frozen_blue, frozen_red) = paint_header_test(true);
        assert!(frozen_blue > 200 && frozen_red < 50, "the frozen header is drawn at the top of the view");
        let (loose_blue, loose_red) = paint_header_test(false);
        assert!(!(loose_blue > 200 && loose_red < 50), "the scrolled header is not in view");
    }
}
