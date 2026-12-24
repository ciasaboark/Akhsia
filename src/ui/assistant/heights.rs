//! How tall an item of the chat is when its widget is not there to ask. The height it last had is adjusted to another
//! width by what its text needs there: of each line of text it is remembered how wide it is when it is not wrapped.

use relm4::gtk;
use relm4::gtk::pango;
use relm4::gtk::prelude::*;

/// Taken for an item that has never been measured.
const UNKNOWN: i32 = 40;
/// The space above a line that shows times.
const LINE_GAP: i32 = 4;

/// A text that wraps.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Text {
    /// The height of a line.
    line: i32,
    /// How much narrower than the item the text is.
    inset: i32,
    /// The width of each line when it is not wrapped.
    widths: Vec<i32>,
}

impl Text {
    fn height(&self, width: i32) -> i32 {
        let room = (width - self.inset).max(self.line).max(1);
        let rows: i32 = self.widths.iter().map(|wide| (wide.max(&1) + room - 1) / room).sum();
        rows * self.line
    }
}

pub(super) struct Measured;

impl Measured {
    /// The texts of an item that can wrap, as it is laid out now.
    pub(super) fn texts_of(item: &gtk::Widget) -> Vec<Text> {
        let mut texts = Vec::new();
        collect(item, item, &mut texts);
        texts
    }
}

fn collect(item: &gtk::Widget, widget: &gtk::Widget, texts: &mut Vec<Text>) {
    // What scrolls by itself has a height of its own.
    if !widget.is_visible() || widget.is::<gtk::ScrolledWindow>() {
        return;
    }
    if let Some(label) = widget.downcast_ref::<gtk::Label>() {
        if label.wraps()
            && let Some(bounds) = label.compute_bounds(item)
        {
            texts.push(text_of(label, &bounds, item.width()));
        }
        return;
    }
    let mut child = widget.first_child();
    while let Some(widget) = child {
        collect(item, &widget, texts);
        child = widget.next_sibling();
    }
}

#[allow(clippy::cast_possible_truncation)]
fn text_of(label: &gtk::Label, bounds: &gtk::graphene::Rect, width: i32) -> Text {
    let layout = label.layout().copy();
    layout.set_width(-1);
    let mut widths = Vec::new();
    let mut lines = layout.iter();
    loop {
        widths.push(lines.line_extents().1.width().div_ceil_scale());
        if !lines.next_line() {
            break;
        }
    }
    let count = i32::try_from(widths.len()).unwrap_or(i32::MAX).max(1);
    let widest = widths.iter().copied().max().unwrap_or(0);
    // Its bounds include its padding, and its width does not.
    let (left, outer, across) = (bounds.x().round() as i32, bounds.width().round() as i32, label.width());
    let right = (width - left - outer).max(0);
    // A label that is only as wide as its text says nothing of the room there is. The smaller of the spaces beside
    // it is taken for the padding of what it is in, on both sides.
    let snug = across <= widest + 2 && label.layout().line_count() <= count;
    let inset = if snug { 2 * left.min(right) + outer - across } else { width - across };
    Text { line: (layout.pixel_size().1 / count).max(1), inset, widths }
}

trait Scaled {
    fn div_ceil_scale(self) -> i32;
}

impl Scaled for i32 {
    /// Pango units as whole pixels, rounded up.
    fn div_ceil_scale(self) -> i32 {
        (self + pango::SCALE - 1) / pango::SCALE
    }
}

/// The height of an item at any width.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Height {
    /// The width and height when the item was last laid out.
    known: Option<(i32, i32)>,
    texts: Vec<Text>,
    /// The lines with times it shows now, how many of them are in the known height, and how tall one is.
    lines: i32,
    lines_known: i32,
    line: i32,
}

impl Height {
    pub(super) fn measured(&mut self, width: i32, height: i32) {
        if self.known != Some((width, height)) {
            // What was known of its texts may no longer be so.
            self.texts.clear();
        }
        self.known = Some((width, height));
        self.lines_known = self.lines;
    }

    pub(super) fn set_texts(&mut self, texts: Vec<Text>) {
        self.texts = texts;
    }

    /// Returns whether the height changed.
    pub(super) fn set_lines(&mut self, lines: i32, line: i32) -> bool {
        self.line = line;
        std::mem::replace(&mut self.lines, lines) != lines
    }

    pub(super) fn last(&self) -> Option<i32> {
        self.known.map(|(_, height)| height)
    }

    pub(super) fn at(&self, width: i32) -> i32 {
        let more = (self.lines - self.lines_known) * (self.line + LINE_GAP);
        let height = match self.known {
            None => UNKNOWN,
            Some((known, height)) if known == width => height,
            Some((known, height)) => {
                let change: i32 = self.texts.iter().map(|text| text.height(width) - text.height(known)).sum();
                height + change
            }
        };
        (height + more).max(1)
    }

    /// Adjusts what is known to a font whose lines are `by` times as tall.
    #[allow(clippy::cast_possible_truncation)]
    pub(super) fn scale(&mut self, by: f64) {
        let scaled = |size: i32| (f64::from(size) * by).round() as i32;
        if let Some((_, height)) = &mut self.known {
            *height = scaled(*height);
        }
        for text in &mut self.texts {
            text.line = scaled(text.line).max(1);
            text.widths.iter_mut().for_each(|width| *width = scaled(*width));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(width: i32, height: i32, widths: &[i32]) -> Height {
        let mut item = Height::default();
        item.measured(width, height);
        item.set_texts(vec![Text { line: 20, inset: 10, widths: widths.to_vec() }]);
        item
    }

    #[test]
    fn a_height_follows_the_width_by_what_the_text_needs() {
        // Five lines and two lines at 400, with 30 of something else.
        let item = item(410, 170, &[1840, 620]);
        assert_eq!(item.at(410), 170);
        assert_eq!(item.at(710), 110, "three lines and one");
        assert_eq!(item.at(210), 310, "ten lines and four");
        assert!(item.at(1) > 0);
        assert_eq!(Height::default().at(300), UNKNOWN);
    }

    #[test]
    fn a_height_follows_the_font_and_the_lines_with_times() {
        let mut item = item(410, 170, &[1840, 620]);
        assert!(item.set_lines(2, 16) && !item.set_lines(2, 16));
        assert_eq!(item.at(410), 170 + 2 * 20);
        item.measured(410, 205);
        assert_eq!(item.at(410), 205, "a measured height has them already");
        assert!(item.set_lines(0, 16));
        assert_eq!(item.at(410), 165);
        item.scale(2.0);
        assert_eq!(item.last(), Some(410));
    }
}
