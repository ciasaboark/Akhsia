//! The last step: text with places where a line can be broken, and how that becomes lines. It knows nothing of SQL.

use super::options::Indentation;

#[derive(Clone, Debug)]
pub(super) struct Document {
    part: Part,
    /// How long it is on one line, in characters. Nothing when it cannot be on one.
    width: Option<usize>,
    /// Whether it ends with a comment that nothing can follow on the line.
    ends_line: bool,
}

#[derive(Clone, Debug)]
enum Part {
    Text(String),
    Space,
    /// A new line, or in a group that fits on one line a space, or nothing.
    Line { flat_space: bool, blank_lines: usize },
    /// Starts a new line unless there is nothing on this one yet.
    FreshLine { blank_lines: usize },
    /// Whatever comes next has to be on a new line.
    EndOfLine,
    /// A comment up to the end of the line. A group that it ends does not have to be broken for it.
    LastOnLine(Box<Document>),
    /// The group around it has to be broken.
    Break,
    Indent(Box<Document>),
    /// On one line if it is not longer than `limit` and fits.
    Group { limit: usize, inside: Box<Document> },
    /// As many on each line as fit.
    Fill(Vec<Document>),
    List(Vec<Document>),
}

pub(super) fn text(text: impl Into<String>) -> Document {
    let text = text.into();
    let width = (!text.contains('\n')).then(|| text.chars().count());
    Document { part: Part::Text(text), width, ends_line: false }
}

pub(super) fn space() -> Document {
    Document { part: Part::Space, width: Some(1), ends_line: false }
}

/// A space, or a new line.
pub(super) fn line() -> Document {
    line_after(0)
}

/// The same, with blank lines before it when it is a new line.
pub(super) fn line_after(blank_lines: usize) -> Document {
    Document { part: Part::Line { flat_space: true, blank_lines }, width: Some(1), ends_line: false }
}

/// Nothing, or a new line.
pub(super) fn soft_line() -> Document {
    Document { part: Part::Line { flat_space: false, blank_lines: 0 }, width: Some(0), ends_line: false }
}

pub(super) fn fresh_line(blank_lines: usize) -> Document {
    Document { part: Part::FreshLine { blank_lines }, width: None, ends_line: false }
}

pub(super) fn end_of_line() -> Document {
    Document { part: Part::EndOfLine, width: None, ends_line: false }
}

pub(super) fn broken() -> Document {
    Document { part: Part::Break, width: None, ends_line: false }
}

pub(super) fn indent(inside: Document) -> Document {
    Document { width: inside.width, ends_line: inside.ends_line, part: Part::Indent(Box::new(inside)) }
}

pub(super) fn group(limit: usize, inside: Document) -> Document {
    Document { width: inside.width, ends_line: inside.ends_line, part: Part::Group { limit, inside: Box::new(inside) } }
}

/// A comment that goes on to the end of the line.
pub(super) fn last_on_line(comment: Document) -> Document {
    Document { part: Part::LastOnLine(Box::new(comment)), width: Some(0), ends_line: true }
}

pub(super) fn fill(items: Vec<Document>) -> Document {
    let spaces = items.len().saturating_sub(1);
    let (width, ends_line) = together(&items);
    Document { part: Part::Fill(items), width: width.map(|width| width + spaces), ends_line }
}

pub(super) fn list(parts: Vec<Document>) -> Document {
    let (width, ends_line) = together(&parts);
    Document { part: Part::List(parts), width, ends_line }
}

/// How wide `parts` are on one line, and whether a comment ends them.
fn together(parts: &[Document]) -> (Option<usize>, bool) {
    let (mut width, mut ends_line) = (Some(0), false);
    for part in parts.iter().filter(|part| !part.is_empty()) {
        width = if ends_line { None } else { width };
        width = width.zip(part.width).map(|(all, one)| all + one);
        ends_line = part.ends_line;
    }
    (width, ends_line)
}

impl Document {
    fn is_empty(&self) -> bool {
        match &self.part {
            Part::Text(text) => text.is_empty(),
            Part::List(parts) => parts.iter().all(Self::is_empty),
            Part::Indent(inside) | Part::Group { inside, .. } => inside.is_empty(),
            _ => false,
        }
    }
}

pub(super) struct Printer {
    pub(super) line_width: usize,
    pub(super) indentation: Indentation,
    pub(super) indent_width: usize,
}

impl Printer {
    pub(super) fn print(&self, document: &Document) -> String {
        let mut page = Page { printer: self, text: String::new(), column: 0, new_lines: 0, is_empty: true, space: false, must_end: false };
        page.print(document, 0, false, 0);
        page.text
    }
}

struct Page<'a> {
    printer: &'a Printer,
    text: String,
    column: usize,
    /// These are only written once there is text for the next line, as then its indentation is known.
    new_lines: usize,
    is_empty: bool,
    space: bool,
    must_end: bool,
}

impl Page<'_> {
    fn end_line(&mut self, blank_lines: usize) {
        self.new_lines = self.new_lines.max(1 + blank_lines);
        self.must_end = false;
        self.space = false;
    }

    fn write(&mut self, text: &str, depth: usize) {
        if text.is_empty() {
            return;
        }
        if self.must_end {
            self.end_line(0);
        }
        if self.new_lines > 0 || self.is_empty {
            if !self.is_empty {
                self.text.extend(std::iter::repeat_n('\n', self.new_lines));
            }
            match self.printer.indentation {
                Indentation::Spaces => self.text.extend(std::iter::repeat_n(' ', depth * self.printer.indent_width)),
                Indentation::Tabs => self.text.extend(std::iter::repeat_n('\t', depth)),
            }
            self.column = depth * self.printer.indent_width;
            (self.new_lines, self.space) = (0, false);
        }
        if std::mem::take(&mut self.space) {
            self.text.push(' ');
            self.column += 1;
        }
        self.text.push_str(text);
        self.column = match text.rsplit_once('\n') {
            Some((_, last)) => last.chars().count(),
            None => self.column + text.chars().count(),
        };
        self.is_empty = false;
    }

    /// Where the next text would start.
    fn next_column(&self, depth: usize) -> usize {
        if self.new_lines > 0 || self.must_end || self.is_empty { depth * self.printer.indent_width } else { self.column + usize::from(self.space) }
    }

    /// `after` is how much text has to go on the same line after `document`.
    fn print(&mut self, document: &Document, depth: usize, is_flat: bool, after: usize) {
        match &document.part {
            Part::Text(text) => self.write(text, depth),
            Part::Space => self.space = true,
            Part::Line { flat_space, .. } if is_flat => self.space |= flat_space,
            Part::Line { blank_lines, .. } => self.end_line(*blank_lines),
            Part::FreshLine { blank_lines } => {
                self.end_line(*blank_lines);
            }
            Part::EndOfLine => self.must_end = true,
            Part::Break => {}
            Part::LastOnLine(comment) => {
                self.space = true;
                self.print(comment, depth, is_flat, 0);
                self.must_end = true;
            }
            Part::Indent(inside) => self.print(inside, depth + 1, is_flat, after),
            Part::Group { limit, inside } => {
                let fits = inside.width.is_some_and(|width| width <= *limit && self.next_column(depth) + width + after <= self.printer.line_width);
                self.print(inside, depth, is_flat || fits, after);
            }
            Part::Fill(items) => {
                for (at, item) in items.iter().enumerate() {
                    if at > 0 {
                        let after = if at + 1 == items.len() { after } else { 0 };
                        let fits = item.width.is_some_and(|width| self.next_column(depth) + 1 + width + after <= self.printer.line_width);
                        if is_flat || fits { self.space = true } else { self.end_line(0) }
                    }
                    self.print(item, depth, is_flat, 0);
                }
            }
            Part::List(parts) => {
                for (at, part) in parts.iter().enumerate() {
                    let after = if is_flat || matches!(part.part, Part::Text(_) | Part::Space | Part::Line { .. }) { 0 } else { self.width_after(&parts[at + 1..], after) };
                    self.print(part, depth, is_flat, after);
                }
            }
        }
    }

    /// How much text comes before the next place where a line can be broken.
    fn width_after(&self, parts: &[Document], after: usize) -> usize {
        let mut width = 0;
        for part in parts {
            if !until_line(part, &mut width) || width > self.printer.line_width {
                return width;
            }
        }
        width + after
    }
}

/// Adds the text of `document` up to the first possible new line to `width`. Whether there is none.
fn until_line(document: &Document, width: &mut usize) -> bool {
    match &document.part {
        Part::Text(text) => {
            *width += text.split('\n').next().unwrap_or_default().chars().count();
            !text.contains('\n')
        }
        Part::Space => {
            *width += 1;
            true
        }
        Part::Line { .. } | Part::FreshLine { .. } | Part::EndOfLine | Part::LastOnLine(_) => false,
        Part::Break => true,
        Part::Indent(inside) | Part::Group { inside, .. } => until_line(inside, width),
        Part::Fill(items) => items.first().is_none_or(|item| until_line(item, width)) && items.len() < 2,
        Part::List(parts) => parts.iter().all(|part| until_line(part, width)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn printed(document: &Document, line_width: usize) -> String {
        Printer { line_width, indentation: Indentation::Spaces, indent_width: 2 }.print(document)
    }

    fn call(limit: usize) -> Document {
        let inside = list(vec![soft_line(), text("aaa,"), line(), text("bbb")]);
        list(vec![text("f("), group(limit, list(vec![indent(inside), soft_line()])), text(")"), text(" more")])
    }

    #[test]
    fn a_group_is_on_one_line_if_it_fits() {
        assert_eq!(printed(&call(50), 50), "f(aaa, bbb) more");
        assert_eq!(printed(&call(50), 16), "f(aaa, bbb) more");
        // What comes after it has to fit as well.
        assert_eq!(printed(&call(50), 15), "f(\n  aaa,\n  bbb\n) more");
        assert_eq!(printed(&call(7), 50), "f(\n  aaa,\n  bbb\n) more");
        assert_eq!(printed(&group(50, list(vec![text("a"), line(), text("b"), broken()])), 50), "a\nb");
    }

    #[test]
    fn as_many_as_fit_are_on_a_line() {
        let items = ["1,", "2,", "3,", "4,", "5"].map(text).to_vec();
        assert_eq!(printed(&list(vec![fill(items), text(")")]), 8), "1, 2, 3,\n4, 5)");
    }

    #[test]
    fn nothing_follows_a_comment_on_its_line() {
        let comment = || list(vec![space(), text("-- c"), end_of_line()]);
        assert_eq!(printed(&list(vec![text("a"), comment(), space(), text("b")]), 50), "a -- c\nb");
        assert_eq!(printed(&list(vec![text("a"), comment(), line_after(1), text("b"), comment()]), 50), "a -- c\n\nb -- c");
        assert_eq!(printed(&list(vec![fresh_line(2), text("a"), fresh_line(1), text("b"), line(), fresh_line(0), text("c")]), 50), "a\n\nb\nc");
    }

    #[test]
    fn a_comment_at_its_end_does_not_break_a_group() {
        let of = |after: &str| {
            let inside = list(vec![text("a"), line(), text("b"), last_on_line(text("-- c")), text("")]);
            printed(&list(vec![group(50, inside), text(after)]), 5)
        };
        assert_eq!(of(""), "a b -- c");
        assert_eq!(of("d"), "a b -- c\nd");
        let in_the_middle = list(vec![text("a"), last_on_line(text("-- c")), line(), text("b"), line(), text("d")]);
        assert_eq!(printed(&group(50, in_the_middle), 50), "a -- c\nb\nd");
    }

    #[test]
    fn indentation_is_written_with_what_is_chosen() {
        let document = list(vec![text("a"), indent(list(vec![line(), text("b"), indent(list(vec![line(), text("c")]))]))]);
        let of = |indentation, indent_width| Printer { line_width: 10, indentation, indent_width }.print(&document);
        assert_eq!(of(Indentation::Spaces, 3), "a\n   b\n      c");
        assert_eq!(of(Indentation::Tabs, 3), "a\n\tb\n\t\tc");
    }
}
