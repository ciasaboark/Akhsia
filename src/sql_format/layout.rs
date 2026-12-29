//! The fourth step: where lines can be broken, and what belongs together.

use super::document::{Document, broken, end_of_line, fill, fresh_line, group, indent, last_on_line, line, line_after, list, soft_line, space, text};
use super::options::{FormatOptions, LinePlace, Split, Wrap};
use super::pieces::{Comment, Kind, Piece};
use super::tree::{Block, Clause, ClauseKind, Item, Node, SeparatedBy, Statement, logical_operators};

pub(super) fn lay_out(statements: &[Statement], end: &Piece, options: &FormatOptions) -> Document {
    let layout = Layout { options };
    let mut parts = Vec::new();
    for (at, statement) in statements.iter().enumerate() {
        if at > 0 {
            parts.push(line_after(options.blank_lines_between_statements));
        }
        parts.push(layout.block(&statement.block));
        if let Some(semicolon) = &statement.end {
            if options.semicolon_on_new_line && !statement.block.clauses.is_empty() {
                parts.push(line());
            }
            parts.push(layout.piece(semicolon));
        }
    }
    parts.push(layout.comments_before(end));
    list(parts)
}

struct Layout<'a> {
    options: &'a FormatOptions,
}

impl Layout<'_> {
    fn block(&self, block: &Block) -> Document {
        let mut parts = Vec::new();
        let mut clauses = block.clauses.iter().enumerate().peekable();
        while let Some((at, clause)) = clauses.next() {
            let mut document = self.clause(clause);
            if clause.kind == ClauseKind::Join && let Some((_, on)) = clauses.next_if(|(_, next)| next.kind == ClauseKind::On) {
                document = self.join(document, on);
            }
            // Comments say themselves which blank lines are before them.
            let blank_lines = clause.first().filter(|piece| piece.comments_before.is_empty()).map_or(0, |piece| self.blank_lines(piece.blank_lines));
            // They are no reason to break the clause after them.
            let comments = match clause.head.first() {
                Some(Node::Piece(piece)) => self.comments_before(piece),
                _ => list(Vec::new()),
            };
            let document = list(vec![if at == 0 { list(Vec::new()) } else { line_after(blank_lines) }, comments, document]);
            parts.push(if clause.kind == ClauseKind::Join && self.options.indent_joins { indent(document) } else { document });
        }
        list(parts)
    }

    fn blank_lines(&self, found: usize) -> usize {
        found.min(self.options.most_blank_lines)
    }

    fn clause(&self, clause: &Clause) -> Document {
        let head = self.head(&clause.head);
        let is_with = clause.kind == ClauseKind::With;
        let items: Vec<Document> = clause.items.iter().map(|item| self.nodes(&item.nodes, is_with)).collect();
        if items.is_empty() {
            return head;
        }
        let has_head = !clause.head.is_empty();
        let gap = || if has_head { space() } else { list(Vec::new()) };
        if is_with {
            return list(vec![head, gap(), self.joined(clause, items), broken()]);
        }
        if items.len() == 1 {
            return list(vec![head, gap(), list(items)]);
        }
        let wrap = match clause.kind {
            ClauseKind::Fields => self.options.fields,
            _ if clause.separated_by == SeparatedBy::AndOr => match self.options.conditions {
                Split::Always => Wrap::Always,
                Split::WhenLong => Wrap::WhenLong,
            },
            _ => self.options.lists,
        };
        let before = |document| if self.options.first_item_on_new_line && has_head { list(vec![line(), document]) } else { list(vec![gap(), document]) };
        let limit = self.options.one_line_width;
        match wrap {
            Wrap::Fill => list(vec![head, group(limit, indent(before(self.filled(clause, items))))]),
            Wrap::WhenLong => group(limit, list(vec![head, indent(before(self.joined(clause, items)))])),
            Wrap::Always => list(vec![head, indent(before(self.joined(clause, items))), broken()]),
        }
    }

    /// Without the comments before it, which [`Self::block`] writes.
    fn head(&self, nodes: &[Node]) -> Document {
        let Some((Node::Piece(first), others)) = nodes.split_first() else { return self.nodes(nodes, false) };
        let gap = if others.is_empty() { list(Vec::new()) } else { space() };
        list(vec![text(first.text.as_str()), self.comments_after(first), gap, self.nodes(others, false)])
    }

    /// Several items with their separators and a possible new line between them.
    fn joined(&self, clause: &Clause, items: Vec<Document>) -> Document {
        let place = if clause.separated_by == SeparatedBy::Commas { self.options.commas } else { self.options.logical_operators };
        let mut parts = Vec::new();
        for (item, document) in clause.items.iter().zip(items) {
            if let Some(separator) = &item.separator {
                parts.extend(self.separated(separator, place));
            }
            parts.push(document);
        }
        list(parts)
    }

    fn separated(&self, separator: &Piece, place: LinePlace) -> Vec<Document> {
        let is_word = separator.kind == Kind::Word;
        match place {
            LinePlace::End if is_word => vec![space(), self.piece(separator), line()],
            LinePlace::End => vec![self.piece(separator), line()],
            // A comment after the comma is about what is before it.
            LinePlace::Start if !is_word => vec![self.comments_after(separator), soft_line(), self.comments_before(separator), text(separator.text.as_str()), space()],
            LinePlace::Start => vec![line(), self.piece(separator), space()],
        }
    }

    fn filled(&self, clause: &Clause, items: Vec<Document>) -> Document {
        let separators = clause.items.iter().skip(1).map(|item| item.separator.as_ref()).chain([None]);
        let with_separators = items.into_iter().zip(separators).map(|(item, separator)| match separator {
            Some(separator) if separator.kind == Kind::Word => list(vec![item, space(), self.piece(separator)]),
            Some(separator) => list(vec![item, self.piece(separator)]),
            None => item,
        });
        fill(with_separators.collect())
    }

    fn join(&self, join: Document, on: &Clause) -> Document {
        let conditions = on.items.iter().map(|item| self.nodes(&item.nodes, false)).collect();
        let on_new_line = self.options.join_conditions_on_new_line || (on.items.len() > 1 && self.options.conditions == Split::Always);
        let limit = if on.items.len() > 1 { self.options.one_line_width } else { self.options.line_width };
        let gap = if on.items.is_empty() { list(Vec::new()) } else { space() };
        let inside = vec![line(), self.nodes(&on.head, false), gap, self.joined(on, conditions)];
        // A single condition with a subquery stays beside its join.
        if on.items.len() == 1 && !on_new_line {
            return list(vec![join, group(limit, indent(line())), self.nodes(&on.head, false), space(), self.nodes(&on.items[0].nodes, false)]);
        }
        let break_it = if on_new_line { broken() } else { list(Vec::new()) };
        group(limit, list(vec![join, indent(list(inside)), break_it]))
    }

    /// Nodes one after another.
    fn nodes(&self, nodes: &[Node], open_brackets: bool) -> Document {
        let logical = logical_operators(nodes);
        let has_conditions = logical.contains(&true);
        let mut parts = Vec::new();
        for (at, node) in nodes.iter().enumerate() {
            let document = match node {
                Node::Piece(piece) => self.piece(piece),
                Node::Brackets { open, block, close } => self.brackets(open, block, close.as_ref(), open_brackets),
                Node::Case { head, parts, end } => self.case(head, parts, end.as_ref()),
            };
            let before = match node.first() {
                _ if at == 0 => list(Vec::new()),
                _ if logical[at] => indent(line()),
                piece if piece.space => space(),
                _ => list(Vec::new()),
            };
            parts.push(before);
            parts.push(document);
        }
        if has_conditions { group(self.options.line_width, list(parts)) } else { list(parts) }
    }

    fn brackets(&self, open: &Piece, block: &Block, close: Option<&Piece>, keep_open: bool) -> Document {
        let mut parts = vec![self.piece(open)];
        // Nothing is gained by a line for a single name.
        let is_short = matches!(block.clauses.as_slice(), [clause] if clause.head.is_empty() && clause.items.len() == 1 && is_plain(&clause.items[0]));
        let is_square = open.text != "(";
        let edge = || if self.options.spaces_in_brackets && !is_square { if is_short { space() } else { line() } } else if is_short { list(Vec::new()) } else { soft_line() };
        let inside = if let [clause] = block.clauses.as_slice() && !block.is_query && clause.head.is_empty() { self.list_in_brackets(clause) } else { self.block(block) };
        let last_comments = close.map_or_else(|| list(Vec::new()), |close| self.comments_before(close));
        let split = if keep_open || (block.is_query && self.options.subqueries == Split::Always) { broken() } else { list(Vec::new()) };
        let limit = if block.is_query { self.options.one_line_width } else { self.options.line_width };
        let is_empty = block.clauses.is_empty() && close.is_none_or(|close| close.comments_before.is_empty());
        if !is_empty {
            parts.push(group(limit, list(vec![indent(list(vec![edge(), inside, last_comments])), split, if close.is_some() { edge() } else { list(Vec::new()) }])));
        }
        if let Some(close) = close {
            parts.push(text(close.text.as_str()));
            parts.push(self.comments_after(close));
        }
        list(parts)
    }

    fn list_in_brackets(&self, clause: &Clause) -> Document {
        if clause.items.len() < 2 {
            return self.clause(clause);
        }
        let items: Vec<Document> = clause.items.iter().map(|item| self.nodes(&item.nodes, false)).collect();
        if clause.separated_by == SeparatedBy::AndOr {
            return self.joined(clause, items);
        }
        match if clause.items.iter().all(is_plain) { self.options.values } else { self.options.arguments } {
            Wrap::Fill => self.filled(clause, items),
            Wrap::WhenLong => self.joined(clause, items),
            Wrap::Always => list(vec![self.joined(clause, items), broken()]),
        }
    }

    fn case(&self, head: &[Node], branches: &[Vec<Node>], end: Option<&Piece>) -> Document {
        let mut parts = vec![self.nodes(head, false)];
        parts.extend(branches.iter().map(|branch| indent(list(vec![line(), self.nodes(branch, false)]))));
        if let Some(end) = end {
            parts.extend([line(), self.piece(end)]);
        }
        if self.options.cases == Split::Always {
            parts.push(broken());
        }
        group(self.options.one_line_width, list(parts))
    }

    fn piece(&self, piece: &Piece) -> Document {
        list(vec![self.comments_before(piece), text(piece.text.as_str()), self.comments_after(piece)])
    }

    fn comments_before(&self, piece: &Piece) -> Document {
        let mut parts = Vec::new();
        for comment in &piece.comments_before {
            // One of several lines only keeps its shape when it starts one.
            if (comment.starts_line && comment.ends_line) || comment.text.contains('\n') {
                parts.push(fresh_line(self.blank_lines(comment.blank_lines)));
            } else {
                parts.push(space());
            }
            parts.push(self.comment(comment, true));
            parts.push(if comment.ends_line { end_of_line() } else { space() });
        }
        // Blank lines after the last one are kept as well.
        if piece.comments_before.last().is_some_and(|comment| comment.ends_line) && self.blank_lines(piece.blank_lines) > 0 {
            parts.push(fresh_line(self.blank_lines(piece.blank_lines)));
        }
        list(parts)
    }

    fn comments_after(&self, piece: &Piece) -> Document {
        let comments = piece.comments_after.iter().map(|comment| {
            let document = self.comment(comment, false);
            if comment.is_line { last_on_line(document) } else { list(vec![space(), document]) }
        });
        list(comments.collect())
    }

    fn comment(&self, comment: &Comment, keeps_shape: bool) -> Document {
        let width = self.options.comment_width.filter(|_| comment.starts_line && comment.ends_line);
        let mut lines = lines_of(comment, width, keeps_shape).into_iter();
        let mut parts = vec![text(lines.next().unwrap_or_default())];
        for next in lines {
            // An empty line of a comment is still one.
            parts.push(if next.is_empty() { text("\n") } else { list(vec![fresh_line(0), text(next)]) });
        }
        list(parts)
    }
}

/// Whether it is only a name or a value.
fn is_plain(item: &Item) -> bool {
    let is_plain = |node: &Node| matches!(node, Node::Piece(piece) if matches!(piece.kind, Kind::Word | Kind::Name | Kind::Value | Kind::Period | Kind::Sign));
    let is_simple = |node: &Node| matches!(node, Node::Piece(piece) if piece.kind != Kind::Period && piece.kind != Kind::Sign);
    let has_period = item.nodes.iter().any(|node| node.first().kind == Kind::Period);
    item.nodes.iter().all(is_plain) && (has_period || item.nodes.iter().filter(|node| is_simple(node)).count() <= 1)
}

/// The lines of a comment without the indentation that they share, none longer than `width` if its words allow that.
fn lines_of(comment: &Comment, width: Option<usize>, keeps_shape: bool) -> Vec<String> {
    let lines: Vec<&str> = comment.text.lines().map(str::trim_end).collect();
    let indentation = |line: &str| line.chars().take_while(|value| value.is_whitespace()).count();
    let shared = lines.iter().skip(1).filter(|line| !line.is_empty()).map(|line| indentation(line)).min().unwrap_or(0);
    // Lines that were further right than the start of the comment stay so.
    let kept = if keeps_shape { " ".repeat(shared.saturating_sub(comment.column)) } else { String::new() };
    let lines = lines.iter().enumerate().map(|(at, line)| match at {
        0 => (*line).to_owned(),
        _ if line.is_empty() => String::new(),
        _ => kept.clone() + &line.chars().skip(shared).collect::<String>(),
    });
    // These say something to the database.
    let is_hint = ["/*+", "/*!", "--+"].iter().any(|start| comment.text.starts_with(start));
    match width.filter(|_| !is_hint) {
        Some(width) => lines.flat_map(|line| wrapped(&line, comment.is_line, width)).collect(),
        None => lines.collect(),
    }
}

/// One line of a comment as several that start the same way.
fn wrapped(line: &str, is_line: bool, width: usize) -> Vec<String> {
    if line.chars().count() <= width {
        return vec![line.to_owned()];
    }
    let words_start = line.find(|value: char| !value.is_whitespace() && !"-#/*".contains(value)).unwrap_or(line.len());
    let (start, words) = line.split_at(words_start);
    // The end of the start of a line comment has to stay: `--a` can be none.
    let next_start = if is_line { start.to_owned() } else { start.replace("/*", "  ").replace("/**", "   ") };
    let mut lines = Vec::new();
    let mut current = start.to_owned();
    let mut is_empty = true;
    for word in words.split_whitespace() {
        if !is_empty && current.chars().count() + 1 + word.chars().count() > width {
            lines.push(std::mem::replace(&mut current, next_start.clone()));
            is_empty = true;
        }
        if !is_empty {
            current.push(' ');
        }
        current.push_str(word);
        is_empty = false;
    }
    lines.push(current);
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    fn comment(text: &str, column: usize) -> Comment {
        Comment { text: text.to_owned(), is_line: !text.starts_with("/*"), starts_line: true, ends_line: true, column, blank_lines: 0 }
    }

    #[test]
    fn long_comments_are_wrapped_between_words() {
        assert_eq!(lines_of(&comment("-- one two three", 0), Some(10), true), ["-- one two", "-- three"]);
        assert_eq!(lines_of(&comment("-- one two three", 0), None, true), ["-- one two three"]);
        assert_eq!(lines_of(&comment("-- unbreakable-word", 0), Some(10), true), ["-- unbreakable-word"]);
        assert_eq!(lines_of(&comment("/* one two three */", 0), Some(11), true), ["/* one two", "   three */"]);
        assert_eq!(lines_of(&comment("/*+ index(a b) parallel */", 0), Some(10), true), ["/*+ index(a b) parallel */"]);
        assert_eq!(lines_of(&comment("-- ---------------", 0), Some(10), true), ["-- ---------------"]);
    }

    #[test]
    fn the_lines_of_a_comment_keep_their_shape() {
        assert_eq!(lines_of(&comment("/* a\n     * b\n\n       c */", 4), None, true), ["/* a", " * b", "", "   c */"]);
        assert_eq!(lines_of(&comment("/* a\nb */", 4), None, true), ["/* a", "b */"]);
    }
}
