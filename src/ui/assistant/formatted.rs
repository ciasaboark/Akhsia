//! The conversation as Markdown, with a heading for each message that says what it is.

use std::ops::Range;

use akhsia_ai::agent::Span;
use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag};

use super::approval_card::verdict;
use super::items::{Kept, pretty, tool_state};
use super::markdown::{self, Block};
use crate::assistant::transcript::{ChangeState, Item, NoticeKind};

/// What of an item is copied: from a character of one of its pieces to one of another. All of it without.
pub(super) type Part = Option<((usize, usize), (usize, usize))>;

/// How far the headings inside a response move down, to stay below those of the messages.
const DEEPER: usize = 2;

/// An item as Markdown, or part of it. `times` is added to its heading. Empty when the item has nothing to copy.
pub(super) fn item(item: &Item, kept: &Kept, part: Part, times: Option<&str>) -> String {
    let (what, body) = match item {
        Item::User(text) => ("User".to_owned(), slice(text, part).to_owned()),
        Item::Thinking(text) => ("Thinking".to_owned(), quoted(slice(text, part))),
        Item::Response(source) => ("Assistant".to_owned(), part.map_or_else(|| whole(source), |(from, to)| blocks(&markdown::parse(source), from, to))),
        Item::Notice { kind, text } => (match kind { NoticeKind::Information => "Notice", NoticeKind::Warning => "Warning" }.to_owned(), slice(text, part).to_owned()),
        Item::Error { full, .. } if part.is_none() => ("Error".to_owned(), full.clone()),
        Item::Error { short, full } => ("Error".to_owned(), slice(if kept.is_open() { full } else { short }, part).to_owned()),
        Item::Continue(reason) => ("Limit reached".to_owned(), slice(reason, part).to_owned()),
        Item::Tool { call, outcome, approved, advice } => {
            let (_, state, _) = tool_state(outcome.as_ref().map(|(status, _)| *status), *approved);
            let mut sections = vec![format!("**Arguments**\n\n{}", fenced("json", &pretty(&call.input)))];
            if let Some((_, result)) = outcome {
                let shown = serde_json::from_str(result).map_or_else(|_| fenced("", result), |value| fenced("json", &pretty(&value)));
                sections.push(format!("**Result**\n\n{shown}"));
            }
            if !advice.is_empty() {
                sections.push(format!("**Instructions to the model**\n\n{advice}"));
            }
            (format!("Tool call: {} ({state})", call.name), sections.join("\n\n"))
        }
        Item::Approval { preview, state, .. } => {
            let description: String = preview.description.iter().map(|span| match span { Span::Text(text) => text.clone(), Span::Name(name) => format!("**{name}**") }).collect();
            let warnings = preview.warnings.iter().map(|warning| format!("Warning: {warning}"));
            let body: Vec<String> = std::iter::once(description).chain(warnings).filter(|text| !text.is_empty()).collect();
            (format!("Approval: {} ({})", preview.title, verdict(state).1.unwrap_or_else(|| "Waiting".to_owned())), body.join("\n\n"))
        }
        Item::Changes(rows) => {
            let lines: Vec<String> = rows
                .iter()
                .map(|row| match &row.state {
                    ChangeState::Applied => format!("- {}", row.label),
                    ChangeState::Reverted => format!("- {} (reverted)", row.label),
                    ChangeState::Kept(why) => format!("- {} (could not be reverted: {why})", row.label),
                })
                .collect();
            ("Changes".to_owned(), lines.join("\n"))
        }
    };
    let heading = times.map_or_else(|| format!("## {what}"), |times| format!("## {what} · {times}"));
    let is_card = matches!(item, Item::Tool { .. } | Item::Approval { .. });
    if body.trim().is_empty() { if is_card { heading } else { String::new() } } else { format!("{heading}\n\n{body}") }
}

/// Part of an item that has a single piece.
fn slice(text: &str, part: Part) -> &str {
    part.map_or(text, |((_, from), (_, to))| super::selecting::part(text, from..to.max(from)))
}

fn quoted(text: &str) -> String {
    text.lines().map(|line| if line.is_empty() { ">".to_owned() } else { format!("> {line}") }).collect::<Vec<_>>().join("\n")
}

/// The longest row of backticks in a text.
fn ticks(text: &str) -> usize {
    text.split(|character| character != '`').map(str::len).max().unwrap_or(0)
}

/// A code block whose fence is longer than any in the text.
fn fenced(language: &str, text: &str) -> String {
    let fence = "`".repeat((ticks(text) + 1).max(3));
    format!("{fence}{language}\n{}\n{fence}", text.trim_end_matches('\n'))
}

/// A response as the model wrote it, with its headings moved down. A code block that is still being written is closed,
/// so that it does not take in what follows.
fn whole(source: &str) -> String {
    let mut written = String::new();
    let mut copied = 0;
    let mut open = None;
    for (event, range) in Parser::new_ext(source, Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH).into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                let text = &source[range.clone()];
                written.push_str(&source[copied..range.start]);
                let hashes = "#".repeat((level as usize + DEEPER).min(6));
                if text.starts_with('#') {
                    written.push_str(&hashes);
                    copied = range.start + (text.len() - text.trim_start_matches('#').len());
                } else {
                    // One that is underlined.
                    let text = text.trim_end();
                    let lines: Vec<&str> = text.lines().collect();
                    written.push_str(&format!("{hashes} {}", lines[..lines.len().saturating_sub(1)].join(" ")));
                    copied = range.start + text.len();
                }
            }
            Event::Start(Tag::CodeBlock(CodeBlockKind::Fenced(_))) => {
                let text = &source[range];
                let mark = text.chars().next().unwrap_or('`');
                let fence: String = text.chars().take_while(|character| *character == mark).collect();
                let lines: Vec<&str> = text.trim_end().lines().collect();
                let closed = lines.len() > 1 && lines.last().is_some_and(|line| line.trim_start_matches(['>', ' ']).starts_with(&fence));
                open = (!closed).then_some(fence);
            }
            _ => {}
        }
    }
    written.push_str(&source[copied..]);
    let mut written = written.trim().to_owned();
    if let Some(fence) = open {
        written.push('\n');
        written.push_str(&fence);
    }
    written
}

/// Part of a response, written anew from what is shown.
fn blocks(blocks: &[Block], from: (usize, usize), to: (usize, usize)) -> String {
    let mut written = String::new();
    let mut listed = false;
    let mut piece = 0;
    let mut rule = false;
    for block in blocks {
        if *block == Block::Rule {
            rule = !written.is_empty();
            continue;
        }
        let index = piece;
        piece += 1;
        if index < from.0 || index > to.0 {
            continue;
        }
        let range = (if index == from.0 { from.1 } else { 0 })..(if index == to.0 { to.1 } else { usize::MAX });
        if range.is_empty() {
            continue;
        }
        let in_list = matches!(block, Block::Item { .. }) && range.start == 0;
        let text = shown(block, range);
        if text.is_empty() {
            continue;
        }
        if !written.is_empty() {
            written.push_str(if rule { "\n\n---\n\n" } else if listed && in_list { "\n" } else { "\n\n" });
        }
        written.push_str(&text);
        (listed, rule) = (in_list, false);
    }
    written
}

fn shown(block: &Block, range: Range<usize>) -> String {
    let text = |text: &str| super::selecting::part(text, range.clone()).to_owned();
    match block {
        Block::Text(markup) => plain_start(inline(markup, &range).trim_start()),
        Block::Heading { level, markup } => format!("{} {}", "#".repeat((usize::from(*level) + DEEPER).min(6)), inline(markup, &range)),
        Block::Item { depth, marker, markup } => {
            let marker = if marker == "•" { "-" } else { marker };
            let marker = if range.start == 0 { format!("{}{marker} ", "    ".repeat(*depth)) } else { String::new() };
            format!("{marker}{}", inline(markup, &range))
        }
        Block::Quote(markup) => quoted(&inline(markup, &range)),
        Block::Code { language, code } => fenced(language, &text(code)),
        Block::Table { text: laid_out, rows } => {
            // Part of a table is no table.
            if range.start > 0 || range.end < laid_out.chars().count() { fenced("", &text(laid_out)) } else { table(rows) }
        }
        Block::Rule => String::new(),
    }
}

/// Keeps lines from being taken for a heading, a list or a quote because of how they begin.
fn plain_start(text: &str) -> String {
    let line = |line: &str| {
        let at = line.len() - line.trim_start_matches(|character: char| character.is_ascii_digit()).len();
        let marks: &[char] = if at > 0 { &['.', ')'] } else { &['#', '-', '+', '>', '='] };
        if line[at..].starts_with(marks) { format!("{}\\{}", &line[..at], &line[at..]) } else { line.to_owned() }
    };
    text.split('\n').map(line).collect::<Vec<_>>().join("\n")
}

fn table(rows: &[Vec<String>]) -> String {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    let line = |row: &[String]| {
        let cells: Vec<String> = (0..columns).map(|column| row.get(column).map_or_else(String::new, |cell| cell.replace('|', "\\|"))).collect();
        format!("| {} |", cells.join(" | "))
    };
    let mut lines: Vec<String> = rows.iter().map(|row| line(row)).collect();
    if !lines.is_empty() {
        lines.insert(1, format!("|{}", " --- |".repeat(columns)));
    }
    lines.join("\n")
}

/// A style that is on, and whether anything has been written in it.
struct Style {
    open: String,
    close: String,
    code: bool,
    written: bool,
}

fn close(written: &mut String, style: &Style) {
    if !style.written {
        return;
    }
    // A mark after a space would not end the style.
    let end = if style.code { written.len() } else { written.trim_end().len() };
    written.insert_str(end, &style.close);
}

/// The characters of `range` of a text with Pango markup, as Markdown.
fn inline(markup: &str, range: &Range<usize>) -> String {
    let mut written = String::new();
    let mut styles: Vec<Style> = Vec::new();
    let (mut rest, mut at, mut before) = (markup, 0, ' ');
    while !rest.is_empty() && at < range.end {
        if let Some((tag, after)) = rest.strip_prefix('<').and_then(|rest| rest.split_once('>')) {
            rest = after;
            if tag.starts_with('/') {
                if let Some(style) = styles.pop() {
                    close(&mut written, &style);
                }
                continue;
            }
            let (open, end) = match tag {
                "b" => ("**".to_owned(), "**".to_owned()),
                "i" => ("*".to_owned(), "*".to_owned()),
                "s" => ("~~".to_owned(), "~~".to_owned()),
                "tt" => {
                    let longest = ticks(rest.split("</tt>").next().unwrap_or_default());
                    let mark = "`".repeat(longest + 1);
                    // Spaces keep the backticks of the text apart from those around it.
                    let space = if longest > 0 { " " } else { "" };
                    (format!("{mark}{space}"), format!("{space}{mark}"))
                }
                _ => {
                    let target = tag.split('"').nth(1).unwrap_or_default().replace("&amp;", "&");
                    ("[".to_owned(), format!("]({target})"))
                }
            };
            styles.push(Style { open, close: end, code: tag == "tt", written: false });
            continue;
        }
        let entity = [("&lt;", '<'), ("&gt;", '>'), ("&amp;", '&'), ("&quot;", '"'), ("&apos;", '\''), ("&#39;", '\'')].into_iter().find_map(|(entity, character)| Some((character, rest.strip_prefix(entity)?)));
        let Some((character, after)) = entity.or_else(|| {
            let character = rest.chars().next()?;
            Some((character, &rest[character.len_utf8()..]))
        }) else {
            break;
        };
        rest = after;
        at += 1;
        if at > range.start {
            let code = styles.iter().any(|style| style.code);
            if code || !character.is_whitespace() {
                for style in styles.iter_mut().filter(|style| !style.written) {
                    written.push_str(&style.open);
                    style.written = true;
                }
            }
            let next = rest.chars().next().unwrap_or(' ');
            let special = match character {
                '*' | '`' | '\\' | '<' => true,
                // Within a word it is only a character.
                '_' => !(before.is_alphanumeric() && next.is_alphanumeric()),
                _ => false,
            };
            match character {
                '\n' if !code => written.push_str("  \n"),
                _ => {
                    if special && !code {
                        written.push('\\');
                    }
                    written.push(character);
                }
            }
        }
        before = character;
    }
    while let Some(style) = styles.pop() {
        close(&mut written, &style);
    }
    written
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assistant::transcript::{ApprovalState, ChangeRow};
    use akhsia_ai::agent::{CallStatus, Preview};
    use akhsia_ai::model::ToolCall;

    const SOURCE: &str = "# Title\n\nSome **bold text** and `a_b` *here*.\n\n- one\n  - deep\n- two\n\n---\n\n> said\n\n```sql\nselect 1\n```\n\n|a|b|\n|-|-|\n|1|x\\|y|\n\nSee [it](akhsia:x).";

    fn response(part: Part) -> String {
        item(&Item::Response(SOURCE.into()), &Kept::default(), part, None)
    }

    #[test]
    fn a_whole_response_is_as_the_model_wrote_it_with_its_headings_lower() {
        assert_eq!(response(None), format!("## Assistant\n\n##{SOURCE}"));
        assert_eq!(whole("Top\n===\n\ntext\n\n##### Low"), "### Top\n\ntext\n\n###### Low");
        assert_eq!(whole("```sh\n# not a heading\n```"), "```sh\n# not a heading\n```");
        // Still arriving.
        assert_eq!(whole("Look:\n\n```sql\nselect"), "Look:\n\n```sql\nselect\n```");
        assert_eq!(whole("```"), "```\n```");
    }

    #[test]
    fn part_of_a_response_keeps_its_formatting() {
        // From "bold text", from its second character.
        assert_eq!(response(Some(((1, 6), (2, 2)))), "## Assistant\n\n**old text** and `a_b` *here*.\n\n- on");
        assert_eq!(response(Some(((1, 9), (1, 12)))), "## Assistant\n\n**te**");
        assert_eq!(response(Some(((0, 0), (7, 99)))), "## Assistant\n\n### Title\n\nSome **bold text** and `a_b` *here*.\n\n- one\n    - deep\n- two\n\n---\n\n> said\n\n```sql\nselect 1\n```\n\n| a | b |\n| --- | --- |\n| 1 | x\\|y |");
        assert_eq!(response(Some(((7, 0), (7, 4)))), "## Assistant\n\n```\na  b\n```");
        assert_eq!(response(Some(((8, 4), (8, 6)))), "## Assistant\n\n[it](akhsia:x)");
    }

    #[test]
    fn what_is_written_again_reads_the_same() {
        for text in ["2 * 3 * 4 and snake_case, _so_ `x`", "a \\ b <b> & \"c\"", "``two ` ticks`` and **a *b* c**", "\\# no heading", "\\- no list", "1\\. neither", "3.5 is a number"] {
            let once = markdown::parse(text);
            let again = blocks(&once, (0, 0), (0, usize::MAX));
            assert_eq!(markdown::parse(&again), once, "{again}");
        }
    }

    #[test]
    fn every_kind_of_message_says_what_it_is() {
        let of = |shown: Item| item(&shown, &Kept::default(), None, None);
        assert_eq!(item(&Item::User("Hi\nthere".into()), &Kept::default(), Some(((0, 1), (0, 5))), Some("12:00")), "## User · 12:00\n\ni\nth");
        assert_eq!(of(Item::Thinking("One\n\ntwo".into())), "## Thinking\n\n> One\n>\n> two");
        assert_eq!(of(Item::Error { short: "Short".into(), full: "In full".into() }), "## Error\n\nIn full");
        let call = ToolCall { id: "1".into(), name: "run_query".into(), input: serde_json::json!({"sql": "select 1"}) };
        let tool = Item::Tool { call: call.clone(), outcome: Some((CallStatus::Succeeded, "{\"rows\":[\"```\"]}".into())), approved: None, advice: String::new() };
        assert_eq!(of(tool), "## Tool call: run_query (Done)\n\n**Arguments**\n\n```json\n{\n  \"sql\": \"select 1\"\n}\n```\n\n**Result**\n\n````json\n{\n  \"rows\": [\n    \"```\"\n  ]\n}\n````");
        let waiting = Item::Tool { call: call.clone(), outcome: None, approved: None, advice: String::new() };
        assert!(of(waiting).starts_with("## Tool call: run_query (Waiting)"));
        let preview = Preview { title: "Allow query edit?".into(), description: vec![Span::Text("Changes ".into()), Span::Name("Orders".into())], details: Vec::new(), warnings: vec!["Slow".into()], approve_label: String::new(), destructive: false };
        assert_eq!(of(Item::Approval { call, preview, state: ApprovalState::Denied }), "## Approval: Allow query edit? (Denied by user)\n\nChanges **Orders**\n\nWarning: Slow");
        let row = |label: &str, state| ChangeRow { id: String::new(), call_id: String::new(), label: label.into(), state };
        assert_eq!(of(Item::Changes(vec![row("Title", ChangeState::Applied), row("Query", ChangeState::Reverted)])), "## Changes\n\n- Title\n- Query (reverted)");
    }
}
