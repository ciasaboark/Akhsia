//! Turns the Markdown the assistant writes into blocks to show. Nothing in it can reach outside the app: only the
//! app's own links stay links, other addresses are dropped, and pictures are shown as their description.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};
use relm4::gtk::glib::markup_escape_text;

pub(crate) use crate::assistant::tools::APP_LINK;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Block {
    /// Pango markup.
    Text(String),
    Heading { level: u8, markup: String },
    /// Pango markup of one item, with its marker and how deeply it is nested.
    Item { depth: usize, marker: String, markup: String },
    Quote(String),
    Code { language: String, code: String },
    /// A table laid out in columns of plain text, and its cells.
    Table { text: String, rows: Vec<Vec<String>> },
    Rule,
}

#[derive(Default)]
struct Builder {
    blocks: Vec<Block>,
    /// The markup of the block being written.
    text: String,
    /// The number of the next item of each list that is open, or none for a bulleted one.
    lists: Vec<Option<u64>>,
    marker: Option<String>,
    quote: usize,
    heading: Option<u8>,
    code: Option<(String, String)>,
    table: Option<Vec<Vec<String>>>,
    /// Whether each open link was kept.
    links: Vec<bool>,
}

impl Builder {
    fn flush(&mut self) {
        let markup = std::mem::take(&mut self.text);
        let markup = markup.trim_end().to_owned();
        if markup.is_empty() && self.marker.is_none() {
            return;
        }
        let block = if let Some(marker) = self.marker.take() {
            Block::Item { depth: self.lists.len().saturating_sub(1), marker, markup }
        } else if let Some(level) = self.heading {
            Block::Heading { level, markup }
        } else if self.quote > 0 {
            Block::Quote(markup)
        } else {
            Block::Text(markup)
        };
        self.blocks.push(block);
    }

    fn write(&mut self, text: &str) {
        if let Some((_, code)) = &mut self.code {
            code.push_str(text);
        } else if let Some(cell) = self.table.as_mut().and_then(|rows| rows.last_mut()).and_then(|row| row.last_mut()) {
            cell.push_str(text);
        } else {
            self.text.push_str(&markup_escape_text(text));
        }
    }

    fn tag(&mut self, markup: &str) {
        if self.code.is_none() && self.table.is_none() {
            self.text.push_str(markup);
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Heading { level, .. } => {
                self.flush();
                self.heading = Some(level as u8);
            }
            Tag::List(first) => {
                self.flush();
                self.lists.push(first);
            }
            Tag::Item => {
                self.flush();
                let marker = match self.lists.last_mut() {
                    Some(Some(number)) => {
                        let marker = format!("{number}.");
                        *number += 1;
                        marker
                    }
                    _ => "•".to_owned(),
                };
                self.marker = Some(marker);
            }
            Tag::BlockQuote(_) => {
                self.flush();
                self.quote += 1;
            }
            Tag::CodeBlock(kind) => {
                self.flush();
                let language = match kind {
                    CodeBlockKind::Fenced(language) => language.split_whitespace().next().unwrap_or_default().to_owned(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((language, String::new()));
            }
            Tag::Table(_) => {
                self.flush();
                self.table = Some(Vec::new());
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(rows) = &mut self.table {
                    rows.push(Vec::new());
                }
            }
            Tag::TableCell => {
                if let Some(row) = self.table.as_mut().and_then(|rows| rows.last_mut()) {
                    row.push(String::new());
                }
            }
            Tag::Emphasis => self.tag("<i>"),
            Tag::Strong => self.tag("<b>"),
            Tag::Strikethrough => self.tag("<s>"),
            Tag::Link { dest_url, .. } => {
                let kept = dest_url.starts_with(APP_LINK) && self.code.is_none() && self.table.is_none();
                if kept {
                    self.text.push_str(&format!("<a href=\"{}\">", markup_escape_text(&dest_url)));
                }
                self.links.push(kept);
            }
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => {
                // The paragraphs of one list item or quote stay apart.
                self.flush();
            }
            TagEnd::Heading(_) => {
                self.flush();
                self.heading = None;
            }
            TagEnd::Item => self.flush(),
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quote = self.quote.saturating_sub(1);
            }
            TagEnd::CodeBlock => {
                if let Some((language, code)) = self.code.take() {
                    self.blocks.push(Block::Code { language, code: code.trim_end_matches('\n').to_owned() });
                }
            }
            TagEnd::Table => {
                if let Some(rows) = self.table.take() {
                    self.blocks.push(Block::Table { text: columns(&rows), rows });
                }
            }
            TagEnd::Emphasis => self.tag("</i>"),
            TagEnd::Strong => self.tag("</b>"),
            TagEnd::Strikethrough => self.tag("</s>"),
            TagEnd::Link => {
                if self.links.pop() == Some(true) {
                    self.text.push_str("</a>");
                }
            }
            _ => {}
        }
    }
}

fn columns(rows: &[Vec<String>]) -> String {
    let count = rows.iter().map(Vec::len).max().unwrap_or(0);
    let widths: Vec<usize> = (0..count)
        .map(|column| rows.iter().filter_map(|row| row.get(column)).map(|cell| cell.chars().count()).max().unwrap_or(0))
        .collect();
    let line = |row: &[String]| {
        let cells: Vec<String> = row.iter().zip(&widths).map(|(cell, width)| format!("{cell:<width$}")).collect();
        cells.join("  ").trim_end().to_owned()
    };
    let mut lines: Vec<String> = rows.iter().map(|row| line(row)).collect();
    if lines.len() > 1 {
        let rule: Vec<String> = widths.iter().map(|width| "─".repeat(*width)).collect();
        lines.insert(1, rule.join("  "));
    }
    lines.join("\n")
}

/// The blocks of `markdown`, which may stop in the middle of anything while it is still arriving.
pub(super) fn parse(markdown: &str) -> Vec<Block> {
    let mut builder = Builder::default();
    for event in Parser::new_ext(markdown, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH) {
        match event {
            Event::Start(tag) => builder.start(tag),
            Event::End(tag) => builder.end(tag),
            Event::Text(text) => builder.write(&text),
            Event::Code(code) => {
                builder.tag("<tt>");
                builder.write(&code);
                builder.tag("</tt>");
            }
            // Raw HTML is shown as it was written.
            Event::Html(html) | Event::InlineHtml(html) => builder.write(&html),
            Event::SoftBreak => builder.write(" "),
            Event::HardBreak => builder.write("\n"),
            Event::Rule => {
                builder.flush();
                builder.blocks.push(Block::Rule);
            }
            _ => {}
        }
    }
    builder.flush();
    builder.blocks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn formatting_becomes_markup_and_text_is_escaped() {
        let blocks = parse("# Title\n\nA **bold** `x<y` & more\n\n- one\n- two\n\n1. first\n");
        assert_eq!(blocks[0], Block::Heading { level: 1, markup: "Title".into() });
        assert_eq!(blocks[1], Block::Text("A <b>bold</b> <tt>x&lt;y</tt> &amp; more".into()));
        assert_eq!(blocks[2], Block::Item { depth: 0, marker: "•".into(), markup: "one".into() });
        assert_eq!(blocks[4], Block::Item { depth: 0, marker: "1.".into(), markup: "first".into() });
    }

    #[test]
    fn only_links_into_the_app_stay_links() {
        let blocks = parse("[in](akhsia:connections) [out](https://example.com/?q=secret) <https://example.org> ![pic](http://x/y.png)");
        let Block::Text(markup) = &blocks[0] else { panic!("no text") };
        assert_eq!(markup.matches("<a ").count(), 1);
        assert!(markup.contains("<a href=\"akhsia:connections\">in</a> out"));
        assert!(!markup.contains("example.com"));
        assert!(!markup.contains("y.png"));
        assert!(markup.ends_with("pic"));
    }

    #[test]
    fn code_is_kept_as_written_even_when_unfinished() {
        let blocks = parse("```sql\nSELECT 1\nFROM t");
        assert_eq!(blocks, vec![Block::Code { language: "sql".into(), code: "SELECT 1\nFROM t".into() }]);
    }

    #[test]
    fn tables_line_up() {
        let blocks = parse("|a|bbb|\n|-|-|\n|cc|d|\n");
        assert_eq!(blocks, vec![Block::Table { text: "a   bbb\n──  ───\ncc  d".into(), rows: vec![vec!["a".into(), "bbb".into()], vec!["cc".into(), "d".into()]] }]);
    }
}
